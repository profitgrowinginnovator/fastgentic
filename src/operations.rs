mod bundle;
pub(crate) mod catalogue;
mod cloud;
pub(crate) mod demo;
mod demo_factory;
mod image;
mod local;
mod plans;
mod profile;
mod sdk;
mod sdk_server;
mod seed;
mod site;
pub(crate) mod values;
use super::{Action, Cli, Failure};
use ed25519_dalek::{
    Signer, SigningKey,
    pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey},
};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::process::Command;

type Result<T> = std::result::Result<T, Failure>;
const EXPIRY: u64 = 2_000_000_000_000;
fn lock_file(path: &Path, busy: &'static str) -> Result<fs::File> {
    // Windows requires read or write access for LockFileEx. Append-only is insufficient.
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(busy.into()),
        Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
    }
}
fn read(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn json_file_bytes(value: &Value) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}
fn write(path: impl AsRef<Path>, value: &Value) -> Result<()> {
    fs::write(path, json_file_bytes(value)?)?;
    Ok(())
}

fn string<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .ok_or_else(|| format!("missing string {key}").into())
}
fn id(name: &str) -> Result<&str> {
    if name.len() > 64
        || !name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("invalid capability or application identifier".into());
    }
    Ok(name)
}
fn installed_lib() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .ok_or("missing installed runtime")?
        .join("libexec/fastgentic"))
}
fn tool(lib: &Path, name: &str) -> PathBuf {
    lib.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}
fn digest(path: impl AsRef<Path>) -> Result<String> {
    Ok(fastgentic_kernel::artifact::digest(&fs::read(path)?))
}
async fn command(lib: &Path, mut c: Command) -> Result<Vec<u8>> {
    c.env("P3_DEV_ROOT", lib.join("tools"))
        .env(
            "RAYON_NUM_THREADS",
            std::env::var_os("RAYON_NUM_THREADS").unwrap_or_else(|| "4".into()),
        )
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let result = tokio::time::timeout(Duration::from_secs(240), c.output()).await??;
    if !result.status.success() {
        let err = &result.stderr;
        return Err(
            String::from_utf8_lossy(&err[err.len().saturating_sub(1500)..])
                .trim()
                .to_owned()
                .into(),
        );
    }
    Ok(result.stdout)
}
// Publish a complete directory atomically without replacing a pre-existing empty directory.
fn publish_directory(source: &Path, dest: &Path) -> std::io::Result<()> {
    #[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        Ok(renameat_with(
            CWD,
            source,
            CWD,
            dest,
            RenameFlags::NOREPLACE,
        )?)
    }
    #[cfg(windows)]
    {
        fs::rename(source, dest)
    }
    #[cfg(not(any(
        target_vendor = "apple",
        target_os = "linux",
        target_os = "android",
        windows
    )))]
    {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "exclusive directory publication unavailable",
        ))
    }
}
fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = dest.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &path)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), path)?;
        } else {
            return Err("unexpected template member".into());
        }
    }
    Ok(())
}
fn init(lib: &Path, path: &Path, example: Option<&str>) -> Result<Value> {
    let template = example
        .map(|n| -> Result<PathBuf> {
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err("expected an alphanumeric example name".into());
            }
            let t = lib.join("examples").join(n);
            if !t.is_dir() {
                return Err(format!("example {n:?} is unavailable in this release").into());
            }
            Ok(t)
        })
        .transpose()?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temp = tempfile::tempdir_in(parent)?;
    let root = temp.path();
    let state = root.join(".fastgentic");
    fs::create_dir(&state)?;
    let mut seed = [0; 32];
    getrandom::fill(&mut seed)?;
    let key = SigningKey::from_bytes(&seed);
    let pem = key.to_pkcs8_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF)?;
    let mut key_file = tempfile::NamedTempFile::new_in(&state)?;
    key_file.write_all(pem.as_bytes())?;
    key_file.persist_noclobber(state.join("development.pem"))?;
    let public_pem = key
        .verifying_key()
        .to_public_key_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF)?;
    fs::write(state.join("development.pub.pem"), public_pem)?;
    write(
        state.join("trust.json"),
        &json!({"development":{"public_key":hex::encode(key.verifying_key().to_bytes()),"revoked":false,"valid_until_unix_ms":EXPIRY}}),
    )?;
    fs::copy(lib.join("local.json"), root.join("infrastructure.json"))?;
    let mut config = json!({"environment":"local","application":"application.wasm","infrastructure":"infrastructure.wasm","public":{"hello.echo":"echo"},"scopes":["invoke:echo"]});
    let fixture = json!({"message":"hello"});
    write(root.join("input.json"), &fixture)?;
    write(
        root.join("application.json"),
        &json!({"schema_version":"1.0","application_id":"hello","version":"1.0.0","capabilities":{"echo":{"kind":"fastgentic.flow@1","permissions":[],"config":{"fields":{"message":"text"},"inputs":["message"],"steps":[{"op":"branch","field":"message","equals":"","yes":[{"op":"reject"}],"no":[]}],"outputs":{"message":"message"}}}},"exports":{"echo":{"protocols":[]}},"tests":{"echo":{"capability":"echo","input":fixture,"expected":fixture}}}),
    )?;
    if let Some(t) = template {
        for entry in fs::read_dir(&t)? {
            let entry = entry?;
            if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|x| x == "json")
            {
                fs::copy(entry.path(), root.join(entry.file_name()))?;
            }
        }
        let app = read(root.join("application.json"))?;
        let mut scopes = Vec::new();
        let mut public = serde_json::Map::new();
        let descriptor = t.join("example.json");
        let named_routes;
        let routes: Vec<&str> = if descriptor.is_file() {
            named_routes = read(&descriptor)?;
            named_routes["public"]
                .as_array()
                .ok_or("expected example public routes")?
                .iter()
                .map(|v| v.as_str().ok_or("invalid example route"))
                .collect::<std::result::Result<_, _>>()?
        } else {
            app["exports"]
                .as_object()
                .ok_or("missing exports")?
                .keys()
                .map(String::as_str)
                .collect()
        };
        for cap in routes {
            id(cap)?;
            if descriptor.is_file() && app["capabilities"].get(cap).is_none() {
                return Err(format!("unknown example capability {cap}").into());
            }
            public.insert(
                format!("{}.{}", string(&app, "application_id")?, cap),
                json!(cap),
            );
            scopes.push(format!("invoke:{cap}"));
        }
        config["public"] = Value::Object(public);
        if t.join("registry").is_dir() {
            copy_tree(&t.join("registry"), &state.join("registry"))?;
            config["registry"] = json!(".fastgentic/registry");
        }
        if descriptor.is_file()
            && let Some(plan) = read(&descriptor)?.get("local_plan")
        {
            if t.join("seed.sqlite").exists()
                || t.join("statements").exists()
                || read(&descriptor)?.get("local_records").is_some()
            {
                return Err("ambiguous record template".into());
            }
            plans::configure(
                lib,
                root,
                example.ok_or("missing template")?,
                &app,
                plan,
                &mut config,
                &mut scopes,
            )?;
        } else if descriptor.is_file()
            && let Some(data) = read(&descriptor)?.get("local_records")
        {
            if t.join("seed.sqlite").exists() {
                return Err("ambiguous local record initialization".into());
            }
            // Internal record calls need an explicit grant but are never
            // added to the public route map as a side effect of seeding.
            let record_scope = format!("invoke:{}", id(string(data, "capability")?)?);
            if !scopes.contains(&record_scope) {
                let allowed = config["public"]
                    .as_object()
                    .ok_or("missing public capabilities")?
                    .values()
                    .filter_map(Value::as_str)
                    .any(|route| {
                        app["capabilities"][route]["permissions"]
                            .as_array()
                            .is_some_and(|values| values.contains(&json!(record_scope)))
                    });
                if !allowed {
                    return Err("local record capability is not a declared dependency".into());
                }
                scopes.push(record_scope);
            }
            let names = seed::initialize(root, &t, &app, data.clone())?;
            config["local_record_contract"] = seed::contract(&app, string(data, "capability")?)?;
            scopes.extend(["fs:sql".into(), "invoke:sql".into()]);
            scopes.extend(names.iter().map(|n| format!("sql:{n}")));
            config["local_sql_statements"] = json!(names);
        } else if t.join("seed.sqlite").is_file() {
            fs::copy(t.join("seed.sqlite"), state.join("seed.sqlite"))?;
            copy_tree(&t.join("statements"), &root.join("statements"))?;
            let mut names = Vec::new();
            for e in fs::read_dir(t.join("statements"))? {
                let p = e?.path();
                if p.extension().is_some_and(|x| x == "sql") {
                    names.push(
                        p.file_stem()
                            .and_then(|s| s.to_str())
                            .ok_or("invalid statement")?
                            .to_owned(),
                    );
                }
            }
            names.sort();
            scopes.extend(["fs:sql".into(), "invoke:sql".into()]);
            scopes.extend(names.iter().map(|n| format!("sql:{n}")));
            config["local_sql_statements"] = json!(names);
        }
        config["scopes"] = json!(scopes);
    }
    write(root.join("fastgentic.json"), &config)?;
    fs::write(
        root.join(".gitignore"),
        ".fastgentic/\n*.wasm\n*.release.json\n*.oci/\n",
    )?;
    publish_directory(root, path)?;
    Ok(json!({"directory":path,"environment":"local"}))
}
fn sign(
    component: &Path,
    cap: &str,
    contract: &str,
    mut grants: Vec<String>,
    config: &Value,
) -> Result<Value> {
    let signing = &config["signing"];
    let (key, id, tenant, expiry) = if signing.is_null() {
        (
            ".fastgentic/development.pem",
            "development",
            "local",
            EXPIRY,
        )
    } else {
        (
            string(signing, "key_file")?,
            string(signing, "key_id")?,
            string(signing, "tenant")?,
            signing["valid_until_unix_ms"]
                .as_u64()
                .ok_or("invalid signing expiry")?,
        )
    };
    let key = SigningKey::from_pkcs8_pem(&fs::read_to_string(key)?)?;
    grants.sort();
    let manifest = serde_json::to_string(
        &json!({"schema":1,"abi":"fastgentic:runtime/application@0.1.0","sha256":digest(component)?,"tenant":tenant,"capability":cap,"contract":contract,"max_grants":grants,"valid_until_unix_ms":expiry}),
    )?;
    Ok(
        json!({"signature":hex::encode(key.sign(manifest.as_bytes()).to_bytes()),"key_id":id,"manifest":manifest}),
    )
}
enum BuildLock<'a> {
    Record(&'a Path),
    Require(&'a Path),
}

impl BuildLock<'_> {
    fn apply(&self, product: &Path) -> Result<()> {
        use std::io::Read;
        let lock = read(product.join("application.lock.json"))?;
        let component = digest(product.join("application.wasm"))?;
        let bytes =
            json_file_bytes(&json!({"schema":1,"compiler":lock,"component_sha256":component}))?;
        match self {
            Self::Record(path) => {
                let parent = std::path::absolute(path)?;
                let mut staged = tempfile::NamedTempFile::new_in(
                    parent.parent().ok_or("invalid lock destination")?,
                )?;
                staged.write_all(&bytes)?;
                staged.as_file().sync_all()?;
                staged.persist_noclobber(path)?;
            }
            Self::Require(path) => {
                let mut expected = Vec::new();
                fs::File::open(path)?
                    .take(bytes.len() as u64 + 1)
                    .read_to_end(&mut expected)?;
                if expected != bytes {
                    return Err("application lock mismatch: check source files, registry and P3 tools before recording a new lock".into());
                }
            }
        }
        Ok(())
    }
}

async fn build(
    lib: &Path,
    config: &Value,
    source: &Path,
    out: Option<&Path>,
    lock: Option<BuildLock<'_>>,
) -> Result<Value> {
    let source = source.canonicalize()?;
    let def = read(&source)?;
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let compiler = tool(lib, "fastgentic-compiler");
    let (component, first, bindings) =
        if def.get("application_id").is_some() || def.get("$include").is_some() {
            let registry = catalogue::registry(lib, config);
            let product = dir.join("compiled");
            let mut cmd = Command::new(&compiler);
            cmd.arg("build")
                .arg(&source)
                .arg(registry.canonicalize()?)
                .arg(&product);
            command(lib, cmd)
                .await
                .map_err(|e| format!("{}: {e}", source.display()))?;
            let app = read(product.join("definition.json"))?;
            seed::compatible(config, &app)?;
            let app_id = id(string(&app, "application_id")?)?;
            let first = app["exports"]
                .as_object()
                .and_then(|x| x.keys().next())
                .ok_or("missing exports")?
                .clone();
            let mut bindings = Vec::new();
            for (k, v) in app["capabilities"]
                .as_object()
                .ok_or("missing capabilities")?
            {
                bindings.push((
                    id(k)?.to_owned(),
                    format!("{app_id}.{k}@1"),
                    serde_json::from_value(v["permissions"].clone())?,
                ));
            }
            if let Some(lock) = lock {
                lock.apply(&product)?;
            }
            (product.join("application.wasm"), first, bindings)
        } else {
            if lock.is_some() {
                return Err("application locks require an application definition".into());
            }
            if def != read(lib.join("local.json"))? {
                return Err(
                    format!("{}: unregistered infrastructure profile", source.display()).into(),
                );
            }
            let wasm = tool(lib, "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools");
            let wat = dir.join("data.wat");
            let data = dir.join("data.wasm");
            let component = dir.join("infrastructure.wasm");
            let mut c = Command::new(&compiler);
            c.arg("embed-definition").arg(&source).arg(&wat);
            command(lib, c).await?;
            let mut c = Command::new(&wasm);
            c.arg("parse").arg(wat).arg("-o").arg(&data);
            command(lib, c).await?;
            let mut c = Command::new(tool(lib, "tools/wac/bin/wac"));
            c.arg("compose").arg(lib.join("local.wac"));
            for (name, dep) in [
                ("data", data),
                ("local", lib.join("local.wasm")),
                ("sqlite", lib.join("sqlite.wasm")),
            ] {
                c.arg("--dep")
                    .arg(format!("fastgentic:{name}={}", dep.display()));
            }
            c.arg("-o").arg(&component);
            command(lib, c).await?;
            let mut c = Command::new(wasm);
            c.args(["validate", "--features", "all"]).arg(&component);
            command(lib, c).await?;
            let first = String::from("execution-store");
            (
                component,
                first.clone(),
                vec![(
                    first,
                    "local.execution-store@1".into(),
                    vec!["execution-store.manage".into(), "fs:state".into()],
                )],
            )
        };
    let Some(out) = out else {
        return Ok(json!({"source":source,"valid":true}));
    };
    if !out.extension().is_some_and(|e| e == "wasm") {
        return Err("output requires a .wasm extension".into());
    }
    let output = std::path::absolute(out)?;
    let parent = output.parent().ok_or("invalid output")?;
    fs::create_dir_all(parent)?;
    let mut releases = serde_json::Map::new();
    for (k, contract, grants) in bindings {
        releases.insert(k.clone(), sign(&component, &k, &contract, grants, config)?);
    }
    let default = releases.get(&first).ok_or("missing exported capability")?;
    for (suffix, data) in [
        ("release.json", serde_json::to_vec_pretty(default)?),
        ("routes.json", serde_json::to_vec_pretty(&releases)?),
        ("wasm", fs::read(&component)?),
    ] {
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        staged.write_all(&data)?;
        staged.persist(output.with_extension(suffix))?;
    }
    Ok(
        json!({"artifact":output,"sha256":digest(&component)?,"capabilities":releases.keys().collect::<Vec<_>>()}),
    )
}
pub(super) async fn dispatch(cli: &Cli, lib: &Path) -> Result<Option<Value>> {
    if let Action::Config {
        scope,
        layer,
        action,
    } = &cli.command
    {
        return Ok(Some(values::configuration(
            scope,
            *layer,
            action,
            cli.environment.as_deref(),
        )?));
    }
    if let Action::Secret { scope, action } = &cli.command {
        return Ok(Some(
            values::secret(scope, action, cli.environment.as_deref()).await?,
        ));
    }
    if let Action::Catalogue {
        schema: Some(schema),
    } = &cli.command
    {
        return Ok(Some(schema.document()?));
    }
    if let Action::DemoService { descriptor } = &cli.command {
        demo::service(descriptor).await?;
        return Ok(Some(Value::Null));
    }
    if let Action::Demo { action } = &cli.command {
        return Ok(Some(demo::operate(action, !cli.json && !cli.quiet).await?));
    }
    if let Action::CloudPreflight { project } = &cli.command {
        let report = cloud::preflight(project).await?;
        if report["activation_risks"]
            .as_array()
            .is_some_and(|risks| !risks.is_empty())
        {
            return Err(format!(
                "{}\nResolve the reported project-wide side effects before enabling APIs.",
                report
            )
            .into());
        }
        return Ok(Some(report));
    }
    if let Action::Bundle {
        rig_adapter,
        directory,
        output,
        signing_key,
    } = &cli.command
    {
        let key = SigningKey::from_pkcs8_pem(&fs::read_to_string(signing_key)?)?;
        return Ok(Some(
            json!({"layout":output,"manifest":bundle::build(directory,output,&key,rig_adapter.as_deref())?}),
        ));
    }
    if let Action::PackageProfile { options } = &cli.command {
        return Ok(Some(profile::package(options)?));
    }
    if let Action::ActivateApplications {
        deployment,
        candidate_index,
        expected_revision,
    } = &cli.command
    {
        return Ok(Some(
            site::activate_applications(deployment, candidate_index, *expected_revision).await?,
        ));
    }
    if let Action::Site { directory, action } = &cli.command {
        return Ok(Some(site::operate(lib, directory, action).await?));
    }
    if let Action::Install {
        layout,
        releases,
        trust,
    } = &cli.command
    {
        return Ok(Some(bundle::install(layout, releases, trust)?));
    }
    if let Action::Deploy {
        artifact,
        cloud,
        dry_run,
        yes,
    } = &cli.command
    {
        let config = read("fastgentic.json")?;
        return Ok(Some(
            cloud::deploy(lib, cloud, &config["gcp"], artifact, *dry_run, *yes).await?,
        ));
    }
    if let Action::Rollback {
        cloud,
        revision,
        dry_run,
        yes,
    } = &cli.command
    {
        if cloud.target == "local" {
            if *dry_run == *yes {
                return Err("choose --dry-run or --yes".into());
            }
            return Ok(Some(
                local::client(json!({"op":"rollback","target":revision,"dry_run":dry_run})).await?,
            ));
        }
        let config = if Path::new("fastgentic.json").try_exists()? {
            read("fastgentic.json")?
        } else {
            json!({})
        };
        return Ok(Some(
            cloud::rollback(cloud, &config["gcp"], revision, *dry_run, *yes).await?,
        ));
    }
    if let Action::Status { cloud } = &cli.command
        && cloud.target == "local"
    {
        return Ok(Some(local::client(json!({"op":"status"})).await?));
    }
    if let Action::Status { cloud } | Action::Logs { cloud } = &cli.command {
        let config = if Path::new("fastgentic.json").try_exists()? {
            read("fastgentic.json")?
        } else {
            json!({})
        };
        return Ok(Some(
            cloud::observe(
                cloud,
                &config["gcp"],
                matches!(cli.command, Action::Logs { .. }),
            )
            .await?,
        ));
    }
    let oci =
        matches!(&cli.command,Action::Package{target,..} if target=="oci" || target=="cloud-run");
    if !oci
        && !matches!(
            &cli.command,
            Action::Sdk { .. }
                | Action::Catalogue { .. }
                | Action::Doctor
                | Action::Init { .. }
                | Action::Build { .. }
                | Action::Validate { .. }
                | Action::Test { .. }
                | Action::Run { .. }
                | Action::Resume { .. }
                | Action::Invoke { .. }
                | Action::Stop
                | Action::Reset { .. }
        )
    {
        return Ok(None);
    }
    if cli.verbose {
        eprintln!(
            "fastgentic {}",
            match cli.command {
                Action::Catalogue { .. } => "catalogue",
                Action::Build { .. } => "build",
                Action::Init { .. } => "init",
                Action::Validate { .. } => "validate",
                Action::Test { .. } => "test",
                Action::Run { .. } => "run",
                Action::Resume { .. } => "resume",
                Action::Invoke { .. } => "invoke",
                Action::Stop => "stop",
                Action::Reset { .. } => "reset",
                _ => "doctor",
            }
        );
    }
    let project = Path::new("fastgentic.json");
    let config = if project.try_exists()? {
        read(project)?
    } else {
        json!({})
    };
    if cli
        .environment
        .as_deref()
        .or(config["environment"].as_str())
        .unwrap_or("local")
        != "local"
    {
        return Err("unsupported local environment".into());
    }
    Ok(Some(match &cli.command {
        Action::Catalogue { .. } => catalogue::list(&catalogue::registry(lib, &config))?,
        Action::Doctor => {
            let mut tools = serde_json::Map::new();
            for n in [
                "fastgentic-host",
                "fastgentic-compiler",
                "sqlite.wasm",
                "local.wasm",
            ] {
                tools.insert(
                    n.into(),
                    json!(digest(if n.ends_with(".wasm") {
                        lib.join(n)
                    } else {
                        tool(lib, n)
                    })?),
                );
            }
            async fn version(lib: &Path, path: PathBuf) -> Result<String> {
                let mut c = Command::new(path);
                c.arg("--version");
                Ok(String::from_utf8(command(lib, c).await?)?.trim().into())
            }
            json!({"native_backend":"rust","project":project.is_file(),"cloud_profile_configured":config.get("gcp").is_some(),"tools":tools,"wac":version(lib,tool(lib,"tools/wac/bin/wac")).await?,"wasm_tools":version(lib,tool(lib,"tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools")).await?})
        }
        Action::Init { directory, example } => init(lib, directory, example.as_deref())?,
        Action::Build {
            source,
            output,
            locked,
        } => {
            build(
                lib,
                &config,
                source,
                Some(output),
                locked.as_deref().map(BuildLock::Require),
            )
            .await?
        }
        Action::Validate { source, write_lock } => {
            build(
                lib,
                &config,
                source,
                None,
                write_lock.as_deref().map(BuildLock::Record),
            )
            .await?
        }
        Action::Test {
            source,
            deployment,
            identity,
            cases,
        } => {
            local::test(
                lib,
                &config,
                source,
                deployment
                    .as_deref()
                    .zip(identity.as_deref())
                    .zip(cases.as_deref())
                    .map(|((p, i), c)| (p, i, c)),
            )
            .await?
        }
        Action::Run {
            artifact,
            watch,
            profile,
            deployment,
            identity,
        } => {
            local::serve(
                lib,
                &config,
                artifact,
                profile,
                (deployment.as_deref(), identity.as_deref()),
                watch.as_deref(),
                cli.quiet,
            )
            .await?;
            Value::Null
        }
        Action::Invoke { capability, input } => {
            local::client(json!({"op":"invoke","capability":capability,"input":read(input)?}))
                .await?
        }
        Action::Resume { execution } => {
            local::client(json!({"op":"resume","execution":execution})).await?
        }
        Action::Stop => local::client(json!({"op":"stop"})).await?,
        Action::Reset { yes } => local::reset(*yes)?,
        Action::Package {
            artifact,
            output,
            target,
            rig_adapter,
        } if target == "cloud-run" => {
            if rig_adapter.is_some() {
                return Err("Rig adapter packaging requires a local OCI target".into());
            }
            image::package(lib, &config["gcp"], artifact, output).await?
        }
        Action::Package {
            artifact,
            output,
            rig_adapter,
            ..
        } => bundle::package(lib, &config, artifact, output, rig_adapter.as_deref()).await?,
        Action::Sdk {
            action:
                crate::SdkAction::Serve {
                    directory,
                    port,
                    token_file,
                    web_assets,
                    principal_digests,
                    parent_stdio,
                    state_dir,
                },
        } => {
            sdk_server::serve(
                directory,
                *port,
                token_file,
                web_assets.as_deref(),
                state_dir.as_deref(),
                principal_digests.as_deref(),
                if *parent_stdio {
                    sdk_server::Startup::Parent
                } else {
                    sdk_server::Startup::Standalone
                },
            )
            .await?;
            Value::Null
        }
        Action::Sdk {
            action: crate::SdkAction::Seed { definition, output },
        } => {
            let seed = serde_json::from_slice(&fs::read(definition)?)?;
            fastgentic_record_seed::create(&seed, output)?;
            json!({"created":true})
        }
        Action::Sdk {
            action:
                crate::SdkAction::Init {
                    directory,
                    target,
                    packages,
                },
        } => sdk::init(lib, directory, target, packages)?,
        _ => unreachable!(),
    }))
}

#[cfg(test)]
mod lock_tests {
    use super::*;

    #[test]
    fn lock_rejects_replacement_and_source_or_component_drift() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = dir.path();
        let path = p.join("release.lock");
        let graph = p.join("application.lock.json");
        let wasm = p.join("application.wasm");
        write(&graph, &json!({"sources":{"a":"first"}}))?;
        fs::write(&wasm, b"original")?;
        BuildLock::Record(&path).apply(p)?;
        assert!(BuildLock::Record(&path).apply(p).is_err());
        BuildLock::Require(&path).apply(p)?;
        fs::write(&wasm, b"changed")?;
        assert!(BuildLock::Require(&path).apply(p).is_err());
        fs::write(&wasm, b"original")?;
        write(&graph, &json!({"sources":{"a":"second"}}))?;
        assert!(BuildLock::Require(&path).apply(p).is_err());
        Ok(())
    }
}
