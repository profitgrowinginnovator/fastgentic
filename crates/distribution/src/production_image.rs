//! Disposable isolated PostgreSQL/image qualification; no cloud resources.
use super::*;
use crate::qualification::cancellation::Cancellation;
use std::{io::Write, process::Stdio};
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key]
        .as_str()
        .ok_or_else(|| format!("missing production fixture field {key}").into())
}

struct Harness<'a> {
    root: PathBuf,
    work: &'a Path,
    ssh: PathBuf,
    cancel: &'a Cancellation,
}
impl Harness<'_> {
    fn call(
        &self,
        stage: &str,
        command: &mut Command,
        input: Option<&[u8]>,
        seconds: u64,
    ) -> Result<Vec<u8>> {
        let output = tempfile::NamedTempFile::new_in(self.work)?;
        let errors = tempfile::NamedTempFile::new_in(self.work)?;
        let mut source = tempfile::NamedTempFile::new_in(self.work)?;
        let stdin = if let Some(bytes) = input {
            source.write_all(bytes)?;
            Stdio::from(fs::File::open(source.path())?)
        } else {
            Stdio::null()
        };
        command.stdout(output.reopen()?).stderr(errors.reopen()?);
        if let Err(error) =
            source_build::execute_with_input(command, stage, seconds, self.cancel, stdin)
        {
            let (_, private_log) = errors.keep().map_err(|error| error.error)?;
            return Err(
                format!("{error}; private diagnostic file {}", private_log.display()).into(),
            );
        }
        if output.as_file().metadata()?.len() > 32 << 20 {
            return Err("production fixture output exceeds bound".into());
        }
        Ok(fs::read(output.path())?)
    }
    fn remote(&self, command: &str, input: Option<&[u8]>) -> Result<Vec<u8>> {
        self.call(
            "isolated-vm-operation",
            Command::new("ssh")
                .args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-F"])
                .arg(&self.ssh)
                .args(["lima-enterprise", command]),
            input,
            1200,
        )
    }
    fn sql(&self, database: &str, sql: &str) -> Result<Vec<u8>> {
        if !database
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("invalid isolated database name".into());
        }
        self.remote(
            &format!("sudo -u postgres psql -XAtqw -v ON_ERROR_STOP=1 -p 49370 -d {database}"),
            Some(sql.as_bytes()),
        )
    }
    fn http(&self, path: &str, request: Option<(&str, Value)>) -> Result<Value> {
        let url = format!("http://127.0.0.1:49513/{path}");
        let bytes = match request {
            // Compilation on the emulated target can take longer than 12 seconds.
            // Retry only read-only startup probes, never a business operation.
            None => self.remote(&format!("curl --retry 120 --retry-connrefused --retry-delay 1 --retry-max-time 240 --max-time 240 -fsS {url}"),None)?,
            Some((token, payload)) => {
                let mut header = format!("Authorization: Bearer {token}\n");
                if let Some(alias) = path.strip_prefix("invoke/") {
                    header.push_str(&format!("Idempotency-Key: fixture-{alias}\n"));
                }
                self.remote(&format!("curl --max-time 240 -fsS -H @- -H 'Content-Type: application/json' --data {} {url}", quote(&payload.to_string())),Some(header.as_bytes()))?
            }
        };
        Ok(serde_json::from_slice(&bytes)?)
    }
}
fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
fn assert_value(actual: &Value, expected: &Value, stage: &str) -> Result<()> {
    if actual != expected {
        return Err(format!("production fixture assertion failed: {stage}").into());
    }
    Ok(())
}
fn protected_volume(harness: &Harness<'_>) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if fs::metadata(harness.work)?.permissions().mode() & 0o077 != 0 {
        return Err("production fixture requires an owner-only directory".into());
    }
    let device = harness.call(
        "fixture-volume-device",
        Command::new("df").arg("-P").arg(harness.work),
        None,
        10,
    )?;
    let text = std::str::from_utf8(&device)?;
    let device = text
        .lines()
        .next_back()
        .and_then(|line| line.split_ascii_whitespace().next())
        .filter(|value| value.starts_with("/dev/"))
        .ok_or("missing fixture volume device")?;
    let info = harness.call(
        "fixture-volume-encryption",
        Command::new("diskutil").args(["info", "-plist", device]),
        None,
        10,
    )?;
    let file = harness.work.join("volume.plist");
    fs::write(&file, info)?;
    let encryption = harness.call(
        "require-encrypted-fixture-volume",
        Command::new("plutil")
            .args(["-extract", "EncryptionThisVolumeProper", "raw", "-o", "-"])
            .arg(&file),
        None,
        10,
    )?;
    if encryption.trim_ascii() != b"true" {
        return Err("production credentials require an encrypted macOS volume".into());
    }
    Ok(())
}

pub(super) fn preflight(lima: &Path, work: &Path, cancel: &Cancellation) -> Result<()> {
    let harness = Harness {
        root: std::env::current_dir()?.canonicalize()?,
        work,
        ssh: lima.join("enterprise/ssh.config").canonicalize()?,
        cancel,
    };
    protected_volume(&harness)?;
    harness.remote("sudo -n -u postgres pg_isready -p 49370 && sudo -n podman image exists gcr.io/distroless/base-debian13@sha256:b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252", None)?;
    Ok(())
}

#[cfg(unix)]
pub(super) fn qualify(cli: &Path, destination: Option<&Path>) -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err(
            "isolated production image fixture requires qualified native Apple Silicon macOS"
                .into(),
        );
    }
    let cli = cli.canonicalize()?;
    let lib = cli
        .parent()
        .and_then(Path::parent)
        .ok_or("invalid qualified CLI layout")?
        .join("libexec/fastgentic");
    let root = std::env::current_dir()?.canonicalize()?;
    let cancel = Cancellation::install()?;
    let temporary = tempfile::Builder::new()
        .prefix("fastgentic-production-image-")
        .tempdir()?;
    let work = temporary.path();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(work, fs::Permissions::from_mode(0o700))?;
    let ssh = PathBuf::from(
        std::env::var_os("LIMA_HOME").ok_or("LIMA_HOME must identify the isolated fixture VM")?,
    )
    .join("enterprise/ssh.config")
    .canonicalize()?;
    let harness = Harness {
        root,
        work,
        ssh,
        cancel: &cancel,
    };
    protected_volume(&harness)?;
    let nonce = harness.call(
        "fixture-identity",
        Command::new("openssl").args(["rand", "-hex", "8"]),
        None,
        10,
    )?;
    let nonce = std::str::from_utf8(&nonce)?.trim();
    if nonce.len() != 16 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid generated fixture identity".into());
    }
    let database = format!("fgsuite_{nonce}");
    let container = format!("fg13-{nonce}");
    let prefix = format!("/tmp/{container}");
    let mut role_created = false;
    let mut database_created = false;
    let outcome = (|| -> Result<()> {
        harness.remote(&format!("mkdir -m 700 {prefix}"), None)?;
        let password = harness.call(
            "fixture-password",
            Command::new("openssl").args(["rand", "-hex", "32"]),
            None,
            10,
        )?;
        let password = std::str::from_utf8(&password)?.trim();
        if password.len() != 64 || !password.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid generated fixture password".into());
        }
        harness.sql(
            "postgres",
            &format!("CREATE ROLE {database} LOGIN PASSWORD '{password}'"),
        )?;
        role_created = true;
        harness.sql("postgres", &format!("CREATE DATABASE {database}"))?;
        database_created = true;
        harness.sql(
            &database,
            &fs::read_to_string(
                harness
                    .root
                    .join("components/providers/postgres/state-v1.sql"),
            )?,
        )?;
        harness.sql(&database,&format!("INSERT INTO fastgentic_state.tenants VALUES('acme',1); GRANT USAGE ON SCHEMA fastgentic_state TO {database}; GRANT SELECT,UPDATE,INSERT,DELETE ON ALL TABLES IN SCHEMA fastgentic_state TO {database}; GRANT USAGE ON ALL SEQUENCES IN SCHEMA fastgentic_state TO {database}"))?;
        let store = work.join("store");
        fs::create_dir(&store)?;
        fs::set_permissions(&store, fs::Permissions::from_mode(0o700))?;
        let mut secret = tempfile::NamedTempFile::new_in(&store)?;
        secret.write_all(password.as_bytes())?;
        secret.as_file().sync_all()?;
        secret
            .persist(store.join("password"))
            .map_err(|e| e.error)?;
        fs::write(store.join("ca.der"),harness.remote("sudo -u postgres openssl x509 -in /var/lib/postgresql/pr10-tls/ca.crt -outform DER",None)?)?;
        write(
            store.join("config.json"),
            &json!({"tenant":"acme","user":database,"database":database,"endpoint":"127.0.0.1:49370","server_name":"localhost","statements":{}}),
        )?;
        harness.call(
            "initialize-image-fixture",
            Command::new(&cli).args(["init", "hello"]).current_dir(work),
            None,
            1200,
        )?;
        let site = work.join("hello");
        let key = work.join("operations.pem");
        harness.call(
            "generate-image-fixture-key",
            Command::new("openssl")
                .args(["genpkey", "-algorithm", "ED25519", "-out"])
                .arg(&key),
            None,
            30,
        )?;
        let public = harness.call(
            "image-fixture-public-key",
            Command::new("openssl")
                .arg("pkey")
                .arg("-in")
                .arg(&key)
                .args(["-pubout", "-outform", "DER"]),
            None,
            30,
        )?;
        if public.len() < 32 {
            return Err("invalid generated fixture public key".into());
        }
        write(
            site.join("production-trust.json"),
            &json!({"operations":{"public_key":hex::encode(&public[public.len()-32..]),"revoked":false,"valid_until_unix_ms":4102444800000_u64}}),
        )?;
        let mut config = read(site.join("fastgentic.json"))?;
        config["signing"] = json!({"key_file":key,"key_id":"operations","tenant":"acme","valid_until_unix_ms":4102444800000_u64});
        let host = harness
            .root
            .join("target/x86_64-unknown-linux-gnu/release/fastgentic-host");
        let ingress = harness
            .root
            .join("target/x86_64-unknown-linux-musl/release/fastgentic-ingress");
        config["gcp"] = json!({"project":"example-project","service":"fastgentic-test","region":"europe-west1","repository":"qualification","service_account":"runtime@example-project.iam.gserviceaccount.com","identity":"caller","public":{"hello.echo":"echo","hello.checkpoint":"checkpoint"},"trust":"production-trust.json","deployment":"prod.json","linux_host":host,"linux_host_sha256":hash(&host)?,"runtime_base":"gcr.io/distroless/base-debian13@sha256:b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252","linux_ingress":ingress,"linux_ingress_sha256":hash(&ingress)?,"max_instances":1,"scheduler_job":"execution-tick","scheduler_target":"https://dispatcher.example.test/tick","state_schema":1,"secrets":{"/secrets/store/password":"ref-0:1","/secrets/store/config.json":"ref-1:1","/secrets/store/ca.der":"ref-2:1"},"smoke":{"capability":"hello.echo","input":{"message":"hello"},"expected":{"message":"hello"}}});
        let mut app = read(site.join("application.json"))?;
        let mut flow = app["capabilities"]["echo"].clone();
        app["capabilities"]["validate"] = flow.clone();
        flow["permissions"] = json!(["invoke:validate"]);
        flow["config"]["steps"].as_array_mut().ok_or("missing starter steps")?.insert(0,json!({"op":"call","target":"validate","contract":"hello.validate@1","input":{"message":"message"},"output":{"message":"message"}}));
        app["capabilities"]["checkpoint"] = flow;
        write(site.join("application.json"), &app)?;
        config["scopes"]
            .as_array_mut()
            .ok_or("missing starter scopes")?
            .extend([json!("invoke:checkpoint"), json!("invoke:validate")]);
        write(site.join("fastgentic.json"), &config)?;
        harness.call(
            "build-signed-image-fixture",
            Command::new(&cli)
                .args(["build", "application.json", "-o", "application.wasm"])
                .current_dir(&site),
            None,
            1200,
        )?;
        let scopes = json!(["execution-store.manage", "fs:execution-store"]);
        write(
            work.join("bindings.json"),
            &json!({"identities":{"store":{"actor":"store","tenant":"acme","scopes":["invoke:state","execution-store.manage","fs:execution-store"]},"caller":{"actor":"caller","tenant":"acme","scopes":["invoke:echo","invoke:checkpoint","invoke:validate"]}},"routes":{"state":{"capability":"execution-store","contract":"local.execution-store@1","max_grants":["execution-store.manage","fs:execution-store","tcp:connect:127.0.0.1:49370"],"provider_transport":{"endpoint":"127.0.0.1:49370","required_scopes":scopes},"files":[{"scope":"fs:execution-store","path":"/secrets/store","guest_path":"/binding","read_only":true}]}}}),
        )?;
        let infra = harness
            .root
            .join("target/pr-10/durable-profile/infrastructure.wasm");
        write(work.join("lock.json"), &json!({"composed":hash(&infra)?}))?;
        harness.call(
            "package-signed-production-profile",
            Command::new(&cli)
                .arg("package-profile")
                .arg("--component")
                .arg(&infra)
                .arg("--lock")
                .arg(work.join("lock.json"))
                .arg("--bindings")
                .arg(work.join("bindings.json"))
                .arg("--signing-key")
                .arg(&key)
                .args([
                    "--key-id",
                    "operations",
                    "--tenant",
                    "acme",
                    "--expiry-ms",
                    "4102444800000",
                    "--output",
                ])
                .arg(site.join("infra"))
                .current_dir(&site)
                .env("PATH", ""),
            None,
            1200,
        )?;
        let mut deployment = read(site.join("infra/deployment.json"))?;
        // Only the digest is included in the packaged deployment. The private
        // fixture header travels on SSH stdin, separately from the store login.
        let token = harness.call(
            "fixture-caller",
            Command::new("openssl").args(["rand", "-hex", "32"]),
            None,
            10,
        )?;
        let token = std::str::from_utf8(&token)?.trim();
        if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid fixture caller token".into());
        }
        let caller = &mut deployment["identities"]["caller"];
        caller["bearer_sha256"] = json!(hex::encode(Sha256::digest(token.as_bytes())));
        caller["expires_unix_ms"] = json!(
            u64::try_from(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_millis()
            )? + 3_600_000
        );
        for field in ["component", "release"] {
            deployment["routes"]["state"][field] = json!(format!(
                "infra/{}",
                deployment["routes"]["state"][field]
                    .as_str()
                    .ok_or("invalid profile path")?
            ));
        }
        for (route, release) in read(site.join("application.routes.json"))?
            .as_object()
            .ok_or("missing signed application routes")?
        {
            let filename = format!("{route}.release.json");
            write(site.join(&filename), release)?;
            deployment["routes"][route] =
                json!({"component":"application.wasm","release":filename});
        }
        deployment["resource_policy"] = read(lib.join("resource-policy.json"))?;
        deployment["execution_limits"] =
            json!({"fuel":600000000,"deadline_ms":120000,"dispatch_depth":8});
        deployment["execution_store"] = json!({"route":"state","contract":"local.execution-store@1","identity":"store","policy_ref":"prod"});
        write(site.join("prod.json"), &deployment)?;
        let plan = harness.call(
            "empty-path-production-plan",
            Command::new(&cli)
                .args(["deploy", "application.wasm", "--target", "gcp", "--dry-run"])
                .current_dir(&site)
                .env("PATH", ""),
            None,
            1200,
        )?;
        if plan
            != harness.call(
                "production-plan-determinism",
                Command::new(&cli)
                    .args(["deploy", "application.wasm", "--target", "gcp", "--dry-run"])
                    .current_dir(&site),
                None,
                1200,
            )?
        {
            return Err("production plan differs with PATH".into());
        }
        harness.call(
            "empty-path-cloud-image-context",
            Command::new(&cli)
                .args([
                    "package",
                    "application.wasm",
                    "--target",
                    "cloud-run",
                    "-o",
                    "image",
                ])
                .current_dir(&site)
                .env("PATH", ""),
            None,
            1200,
        )?;
        for filename in ["password", "config.json", "ca.der"] {
            let secret = fs::read(store.join(filename))?;
            if secret.is_empty() {
                return Err("empty fixture credential".into());
            }
            for entry in fs::read_dir(site.join("image"))? {
                if fs::read(entry?.path())?
                    .windows(secret.len())
                    .any(|part| part == secret)
                {
                    return Err("credential bytes leaked into image context".into());
                }
            }
        }
        if let Some(destination) = destination {
            export(&site, &config, &deployment, destination)?;
        }
        harness.call(
            "copy-private-isolated-image-context",
            Command::new("scp")
                .args(["-rq", "-F"])
                .arg(&harness.ssh)
                .arg(site.join("image"))
                .arg(&store)
                .arg(format!("lima-enterprise:{prefix}/")),
            None,
            1200,
        )?;
        harness.remote(&format!("cd {prefix} && sudo podman build --platform linux/amd64 --pull=never -t {container} image"),None)?;
        harness.remote(&format!("sudo podman save --format docker-archive -o {prefix}/image.tar {container} && sudo chmod 644 {prefix}/image.tar"),None)?;
        harness.call(
            "retrieve-real-built-image",
            Command::new("scp")
                .args(["-q", "-F"])
                .arg(&harness.ssh)
                .arg(format!("lima-enterprise:{prefix}/image.tar"))
                .arg(work.join("image.tar")),
            None,
            1200,
        )?;
        inspect::inspect("image", &work.join("image.tar"), None)?;
        let volumes = ["password", "ca.der", "config.json"]
            .map(|name| {
                format!(
                    "-v {prefix}/store/{name}:/run/fastgentic-volumes/{}/value:ro",
                    hex::encode(Sha256::digest(format!("/secrets/store/{name}")))
                )
            })
            .join(" ");
        harness.remote(
            &format!("chmod 755 {prefix}/store; chmod 444 {prefix}/store/*"),
            None,
        )?;
        let start = format!(
            "sudo podman run -d --name {container} --network host -e PORT=49513 -e RAYON_NUM_THREADS=2 {volumes} {container}"
        );
        harness.remote(&start, None)?;
        assert_value(
            &harness.http("live", None)?,
            &json!({"live":true}),
            "liveness",
        )?;
        assert_value(
            &harness.http("health", None)?,
            &json!({"ready":true}),
            "authenticated store readiness",
        )?;
        let echo = harness.http(
            "invoke/hello.echo",
            Some((token, json!({"message":"hello"}))),
        )?;
        assert_value(
            &serde_json::from_str::<Value>(text(&echo, "output_json")?)?,
            &json!({"message":"hello"}),
            "echo output",
        )?;
        let waiting = harness.http(
            "invoke/hello.checkpoint",
            Some((token, json!({"message":"hello"}))),
        )?;
        assert_value(&waiting["status"], &json!("runnable"), "durable checkpoint")?;
        harness.remote(
            &format!("sudo podman stop {container} && sudo podman rm {container} && {start}"),
            None,
        )?;
        assert_value(
            &harness.http("health", None)?,
            &json!({"ready":true}),
            "replacement readiness",
        )?;
        let reader = format!("{database}_reader");
        harness.sql("postgres", &format!("CREATE ROLE {reader}"))?;
        let reader_outcome = (|| -> Result<()> {
            let sql = fs::read(harness.root.join("deployment/dispatcher/ready.sql"))?;
            harness.remote(&format!("sudo -u postgres psql -p 49370 -X -q -v ON_ERROR_STOP=1 -v tenant=acme -v actor=caller -v reader={reader} -d {database}"),Some(&sql))?;
            if harness.sql(&database,&format!("SELECT has_table_privilege('{reader}','fastgentic_state.executions','SELECT')"))?.trim_ascii()!=b"f" { return Err("dispatcher reader can inspect private execution table".into()); }
            let discover = format!(
                "SET ROLE {reader}; SELECT id FROM fg_dispatch.ready ORDER BY sequence LIMIT 4"
            );
            let ready = harness.sql(&database, &discover)?;
            let ready = std::str::from_utf8(&ready)?
                .trim()
                .lines()
                .collect::<Vec<_>>();
            if ready.len() != 1 {
                return Err("replacement must expose exactly one ready execution".into());
            }
            let result = harness.http("resume", Some((token, json!({"execution":ready[0]}))))?;
            assert_value(
                &result["execution"],
                &json!(ready[0]),
                "resumed execution identity",
            )?;
            assert_value(&result["status"], &json!("completed"), "resumed completion")?;
            assert_value(
                &serde_json::from_str::<Value>(text(&result, "output_json")?)?,
                &json!({"message":"hello"}),
                "resumed output",
            )?;
            if !harness.sql(&database, &discover)?.trim_ascii().is_empty() {
                return Err("completed execution remains ready".into());
            }
            if harness.sql(&database,"SELECT count(*),count(*) FILTER (WHERE state='receipt') FROM fastgentic_state.effects")?.trim_ascii()!=b"1|1" { return Err("independent durable effect/receipt count mismatch".into()); }
            Ok(())
        })();
        let cleanup = Cancellation::for_cleanup();
        let teardown = Harness {
            root: harness.root.clone(),
            work,
            ssh: harness.ssh.clone(),
            cancel: &cleanup,
        };
        let drop_reader = teardown.sql(&database, &format!("DROP OWNED BY {reader}"));
        let drop_role = teardown.sql("postgres", &format!("DROP ROLE {reader}"));
        reader_outcome?;
        drop_reader?;
        drop_role?;
        Ok(())
    })();
    let cleanup = Cancellation::for_cleanup();
    let teardown = Harness {
        root: harness.root.clone(),
        work,
        ssh: harness.ssh.clone(),
        cancel: &cleanup,
    };
    let container_cleanup=teardown.remote(&format!("sudo podman rm -f {container} >/dev/null 2>&1 || true; sudo podman rmi {container} >/dev/null 2>&1 || true; rm -rf {prefix}"),None);
    let db_cleanup = if database_created {
        teardown.sql(
            "postgres",
            &format!("DROP DATABASE {database} WITH (FORCE)"),
        )
    } else {
        Ok(Vec::new())
    };
    let role_cleanup = if role_created {
        teardown.sql("postgres", &format!("DROP ROLE {database}"))
    } else {
        Ok(Vec::new())
    };
    let cleanup_failed = container_cleanup.is_err() || db_cleanup.is_err() || role_cleanup.is_err();
    let result = outcome
        .and(container_cleanup.map(|_| ()))
        .and(db_cleanup.map(|_| ()))
        .and(role_cleanup.map(|_| ()));
    if let Err(error) = result {
        let retained = temporary.keep();
        return Err(format!(
            "{error}; cleanup_failed={cleanup_failed}; private fixture retained at {}",
            retained.display()
        )
        .into());
    }
    println!(
        "{}",
        json!({"stage":"isolated-production-image","passed":true,"checkpoint_survived_replacement":true,"ready_before":1,"ready_after":0,"effects":1,"receipts":1})
    );
    Ok(())
}
fn export(site: &Path, config: &Value, deployment: &Value, destination: &Path) -> Result<()> {
    let site = site.canonicalize()?;
    let mut portable = config["gcp"].clone();
    for key in [
        "linux_host",
        "linux_ingress",
        "linux_host_sha256",
        "linux_ingress_sha256",
    ] {
        portable
            .as_object_mut()
            .ok_or("missing production configuration")?
            .remove(key);
    }
    let mut names = vec!["prod.json".to_owned(), "production-trust.json".to_owned()];
    for route in deployment["routes"]
        .as_object()
        .ok_or("missing production routes")?
        .values()
    {
        for key in ["component", "release"] {
            names.push(text(route, key)?.to_owned());
        }
    }
    let mut files = Vec::new();
    for name in names {
        if name.contains('\\')
            || Path::new(&name)
                .components()
                .any(|part| !matches!(part, std::path::Component::Normal(_)))
        {
            return Err("unsafe public packaging fixture path".into());
        }
        let path = site.join(&name).canonicalize()?;
        if !path.starts_with(&site)
            || ![Some("wasm"), Some("json")].contains(&path.extension().and_then(|v| v.to_str()))
        {
            return Err("unsafe public packaging fixture input".into());
        }
        files.push((name, fs::read(path)?));
    }
    fs::create_dir(destination)?;
    write(
        destination.join("fastgentic.json"),
        &json!({"gcp":portable}),
    )?;
    for (name, bytes) in files {
        let path = destination.join(name);
        fs::create_dir_all(path.parent().ok_or("missing fixture parent")?)?;
        fs::write(path, bytes)?;
    }
    Ok(())
}
#[cfg(not(unix))]
pub(super) fn qualify(_: &Path, _: Option<&Path>) -> Result<()> {
    Err("production image fixture requires the isolated macOS VM".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_packaging_export_rejects_paths_outside_the_fixture() {
        let work = tempfile::tempdir().unwrap();
        let site = work.path().join("site");
        fs::create_dir(&site).unwrap();
        fs::write(work.path().join("outside.json"), b"private fixture").unwrap();
        fs::write(site.join("prod.json"), b"{}").unwrap();
        fs::write(site.join("production-trust.json"), b"{}").unwrap();
        let destination = work.path().join("public");
        assert!(export(&site,&json!({"gcp":{}}),&json!({"routes":{"bad":{"component":"../outside.json","release":"production-trust.json"}}}),&destination).is_err());
        assert!(!destination.exists());
        export(&site,&json!({"signing":{"key_file":"never-export.pem"},"gcp":{"linux_host":"private-build-path","service":"fixture"}}),&json!({"routes":{"valid":{"component":"prod.json","release":"production-trust.json"}}}),&destination).unwrap();
        let exported = read(destination.join("fastgentic.json")).unwrap();
        assert_eq!(exported, json!({"gcp":{"service":"fixture"}}));
        assert!(destination.join("prod.json").is_file());
        assert!(!destination.join("never-export.pem").exists());
        assert_eq!(quote("a'b"), "'a'\\''b'");
    }
}

/// Own only the fresh private Lima home created by this invocation. Never
/// address a default or operator-provided instance during teardown.
pub(super) struct DisposableVm {
    directory: Option<tempfile::TempDir>,
}

fn require_disk(kib: u64) -> Result<()> {
    // Reserve the complete 12 GiB sparse disk, 1 GiB for the compressed
    // image and runner, and leave 3 GiB free for the host.
    if kib < 16 * 1024 * 1024 {
        return Err("temporary Lima VM needs at least 16 GiB free".into());
    }
    Ok(())
}

impl DisposableVm {
    pub(super) fn home(&self) -> &Path {
        self.directory.as_ref().expect("live VM directory").path()
    }
    fn command(&self) -> Command {
        let native = Path::new("/opt/homebrew/bin/limactl");
        let mut command = Command::new(if native.is_file() {
            native
        } else {
            Path::new("limactl")
        });
        command
            .env("LIMA_HOME", self.home())
            .env("LIMA_CACHE_DIR", self.home().join("cache"))
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env_remove("SSH_AUTH_SOCK");
        command
    }
    pub(super) fn start(cancel: &Cancellation) -> Result<Self> {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::Builder::new()
            .prefix("fg-vm-")
            .tempdir_in("/private/tmp")?;
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))?;
        let vm = Self {
            directory: Some(dir),
        };
        let harness = Harness {
            root: std::env::current_dir()?,
            work: vm.home(),
            ssh: vm.home().join("enterprise/ssh.config"),
            cancel,
        };
        let usage = harness.call(
            "check-vm-space",
            Command::new("df").arg("-Pk").arg(vm.home()),
            None,
            10,
        )?;
        let free = std::str::from_utf8(&usage)?
            .lines()
            .next_back()
            .and_then(|s| s.split_whitespace().nth(3))
            .ok_or("missing available space")?
            .parse()?;
        require_disk(free)?;
        protected_volume(&harness)?;
        let config = vm.home().join("fixture.yaml");
        fs::write(
            &config,
            include_bytes!("../../../scripts/pr10/services-vm.yaml"),
        )?;
        source_build::execute(
            vm.command()
                .args(["start", "--tty=false", "--name=enterprise"])
                .arg(&config),
            "create-isolated-vm",
            900,
            cancel,
        )?;
        harness.remote(
            "sudo -n sh -s",
            Some(include_bytes!(
                "../../../scripts/pr10/provision-postgres.sh"
            )),
        )?;
        harness.remote("sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends podman qemu-user-binfmt crun curl ca-certificates && sudo -n podman pull --arch amd64 gcr.io/distroless/base-debian13@sha256:b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252",None)?;
        Ok(vm)
    }
    fn cleanup(&mut self) -> Result<()> {
        if self.directory.is_none() {
            return Ok(());
        }
        if self.home().join("enterprise").try_exists()? {
            let cleanup = Cancellation::for_cleanup();
            let _ = source_build::execute(
                self.command().args(["stop", "enterprise"]),
                "stop-disposable-vm",
                120,
                &cleanup,
            );
            source_build::execute(
                self.command().args(["delete", "--force", "enterprise"]),
                "delete-disposable-vm",
                120,
                &cleanup,
            )?;
        }
        if let Some(directory) = self.directory.take() {
            directory.close()?;
        }
        Ok(())
    }
    pub(super) fn close(mut self) -> Result<()> {
        self.cleanup()
    }
}
impl Drop for DisposableVm {
    fn drop(&mut self) {
        if let Err(error) = self.cleanup()
            && let Some(directory) = self.directory.take()
        {
            eprintln!(
                "Disposable VM cleanup failed: {error}. Retained private directory {}",
                directory.keep().display()
            );
        }
    }
}
#[test]
fn temporary_vm_reserves_host_space() {
    assert!(require_disk(16 * 1024 * 1024 - 1).is_err());
    assert!(require_disk(16 * 1024 * 1024).is_ok());
}

/// Local candidate only. Hosted promotion still requires the protected runner.
#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
#[test]
#[ignore = "creates an isolated Lima VM and requires a prepared candidate installation"]
fn requalify_candidate_in_isolated_vm() -> Result<()> {
    let cli =
        PathBuf::from(std::env::var_os("FASTGENTIC_CANDIDATE_CLI").ok_or("missing candidate CLI")?)
            .canonicalize()?;
    let cancel = Cancellation::install()?;
    let vm = DisposableVm::start(&cancel)?;
    preflight(vm.home(), vm.home(), &cancel)?;
    let mut store = Command::new("python3");
    store
        .args(["scripts/pr10/store-conformance.py"])
        .env("LIMA_HOME", vm.home())
        .env("LIMACTL", "/opt/homebrew/bin/limactl");
    source_build::execute(&mut store, "isolated-store-conformance", 1800, &cancel)?;
    let mut image = Command::new("target/debug/fastgentic-distribution");
    image
        .arg("qualify-production-image")
        .arg(cli)
        .env("LIMA_HOME", vm.home());
    source_build::execute(&mut image, "isolated-candidate-image", 2400, &cancel)?;
    vm.close()
}
