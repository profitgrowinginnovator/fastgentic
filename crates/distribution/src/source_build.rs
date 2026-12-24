//! Pinned maintainer toolchain and real local-source construction, without Python.
use super::*;
use crate::qualification::cancellation::Cancellation;
use std::{
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};
// Linux builds only the portable installer catalogue. Native demo construction
// remains gated by mac() and uses the qualified Apple Silicon toolchain.
const LINUX_CATALOGUE: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));
const NIGHTLY: &str = if LINUX_CATALOGUE {
    "+nightly-2026-12-05-x86_64-unknown-linux-gnu"
} else {
    "+nightly-2026-12-05-aarch64-apple-darwin"
};
const NATIVE: &str = if LINUX_CATALOGUE {
    "+1.97.0-x86_64-unknown-linux-gnu"
} else {
    "+1.97.0-aarch64-apple-darwin"
};
const SDK: &str = if LINUX_CATALOGUE {
    "wasi-sdk-34.0-x86_64-linux"
} else {
    "wasi-sdk-34.0-arm64-macos"
};

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", self.0.id())])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub(super) fn execute(
    command: &mut Command,
    stage: &str,
    seconds: u64,
    cancel: &Cancellation,
) -> Result<()> {
    execute_with_input(command, stage, seconds, cancel, Stdio::null())
}
pub(super) fn execute_with_input(
    command: &mut Command,
    stage: &str,
    seconds: u64,
    cancel: &Cancellation,
    input: Stdio,
) -> Result<()> {
    cancel.check(stage)?;
    command.env_remove("MINISIGN_SECRET_KEY").stdin(input);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    println!(
        "{}",
        json!({"stage":stage,"event":"started","timeout_seconds":seconds})
    );
    let mut process = Process(command.spawn()?);
    let started = Instant::now();
    loop {
        cancel.check(stage)?;
        if let Some(status) = process.0.try_wait()? {
            if !status.success() {
                return Err(format!("{stage} exited with {status}").into());
            }
            println!(
                "{}",
                json!({"stage":stage,"event":"passed","duration_ms":started.elapsed().as_millis()})
            );
            return Ok(());
        }
        if started.elapsed() >= Duration::from_secs(seconds) {
            return Err(format!("{stage} exceeded {seconds}s").into());
        }
        thread::sleep(Duration::from_millis(100));
    }
}
fn mac() -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Err(
            "the pinned source toolchain is qualified only for native Apple Silicon macOS".into(),
        );
    }
    Ok(())
}
fn catalogue_tools() -> Result<()> {
    if LINUX_CATALOGUE { Ok(()) } else { mac() }
}

fn tools_root() -> Result<PathBuf> {
    Ok(std::path::absolute(
        std::env::var_os("P3_DEV_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/private/tmp/fastgentic-p3-qualification")),
    )?)
}
fn p3(tools: &Path) -> Command {
    let sdk = tools.join(SDK);
    let clang = sdk.join("bin/wasm32-wasip3-clang");
    let mut command = Command::new("cargo");
    command
        .arg(NIGHTLY)
        .env("RUSTUP_HOME", tools.join("rustup"))
        .env("P3_DEV_ROOT", tools)
        .env("WASI_SDK_PATH", &sdk)
        .env("CARGO_TARGET_WASM32_WASIP3_LINKER", &clang)
        .env("CC_wasm32_wasip3", &clang)
        .env("AR_wasm32_wasip3", sdk.join("bin/llvm-ar"))
        .env("RUSTFLAGS", "-Clink-self-contained=n")
        .env("CARGO_TARGET_DIR", "target");
    command
}

fn tool_tree(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let metadata = path.symlink_metadata()?;
        let relative = path.strip_prefix(root)?.to_owned();
        if metadata.file_type().is_symlink() {
            files.insert(
                relative,
                format!("link:{}", fs::read_link(&path)?.to_string_lossy()),
            );
        } else if metadata.is_dir() {
            tool_tree(root, &path, files)?;
        } else if metadata.is_file() {
            files.insert(relative, hash(&path)?);
        } else {
            return Err("unsupported extracted toolchain entry".into());
        }
    }
    Ok(())
}
pub(super) fn install(tools: &Path) -> Result<()> {
    catalogue_tools()?;
    let cancel = Cancellation::install()?;
    fs::create_dir_all(tools)?;
    if !tools.symlink_metadata()?.is_dir() {
        return Err("toolchain root must be a real directory".into());
    }
    let artifacts = read(if LINUX_CATALOGUE {
        "spikes/p3/toolchain/catalogue-linux.json"
    } else {
        "spikes/p3/toolchain/artifacts.json"
    })?;
    for item in artifacts
        .as_array()
        .ok_or("invalid pinned toolchain inventory")?
    {
        let name = item["name"].as_str().ok_or("missing toolchain archive")?;
        if Path::new(name).components().count() != 1 {
            return Err("invalid toolchain archive name".into());
        }
        let archive = tools.join(name);
        if !archive.try_exists()? {
            fetch(
                item["url"].as_str().ok_or("missing toolchain URL")?,
                &archive,
                1 << 30,
            )?;
        }
        if item["sha256"] != hash(&archive)? {
            return Err("pinned toolchain archive digest mismatch".into());
        }
        let extracted = tempfile::tempdir_in(tools)?;
        execute(
            Command::new("tar")
                .arg("-xf")
                .arg(&archive)
                .arg("-C")
                .arg(extracted.path()),
            "extract-pinned-toolchain",
            180,
            &cancel,
        )?;
        for entry in fs::read_dir(extracted.path())? {
            let source = entry?.path();
            let destination = tools.join(source.file_name().ok_or("invalid tool directory")?);
            if !source.symlink_metadata()?.is_dir() {
                return Err("toolchain archive must contain directory roots".into());
            }
            if destination.try_exists()? {
                if !destination.symlink_metadata()?.is_dir() {
                    return Err("existing toolchain directory is a link or non-directory".into());
                }
                let (mut expected, mut actual) = (BTreeMap::new(), BTreeMap::new());
                tool_tree(&source, &source, &mut expected)?;
                tool_tree(&destination, &destination, &mut actual)?;
                if expected != actual {
                    return Err(
                        "existing extracted toolchain differs from its pinned archive".into(),
                    );
                }
            } else {
                fs::rename(source, destination)?;
            }
        }
    }
    execute(
        Command::new("rustup")
            .args([
                "toolchain",
                "install",
                &NIGHTLY[1..],
                "--profile",
                "minimal",
                "--component",
                "rust-src,rustfmt,clippy",
                "--target",
                "wasm32-wasip3",
            ])
            .env("RUSTUP_HOME", tools.join("rustup")),
        "install-pinned-p3-rust",
        600,
        &cancel,
    )?;
    // The portable catalogue strips components but does not compose a native demo.
    if !LINUX_CATALOGUE {
        execute(
            Command::new("cargo")
                .arg(NIGHTLY)
                .env("RUSTUP_HOME", tools.join("rustup"))
                .args([
                    "install",
                    "wac-cli",
                    "--version",
                    "0.12.0",
                    "--locked",
                    "--root",
                ])
                .arg(tools.join("wac")),
            "install-pinned-wac",
            900,
            &cancel,
        )?;
    }
    execute(
        Command::new("cargo").args([NATIVE, "fetch", "--locked"]),
        "fetch-locked-source-dependencies",
        300,
        &cancel,
    )
}

fn guests(
    tools: &Path,
    packages: &[&str],
    features: &[String],
    cancel: &Cancellation,
) -> Result<()> {
    let mut command = p3(tools);
    command.args([
        "build",
        "--locked",
        "--offline",
        "--target",
        "wasm32-wasip3",
    ]);
    for package in packages {
        command.args(["-p", package]);
    }
    if !features.is_empty() {
        command.args(["--features", &features.join(",")]);
    }
    execute(&mut command, "build-real-p3-guests", 600, cancel)
}
fn infrastructure(tools: &Path, native: &Path, cancel: &Cancellation) -> Result<()> {
    guests(
        tools,
        &["fastgentic-sqlite-provider", "fastgentic-kernel-fixture"],
        &[],
        cancel,
    )?;
    let out = Path::new("target/pr-05");
    fs::create_dir_all(out)?;
    let registry = read("examples/infrastructure/registry.json")?;
    let providers = registry["providers"]
        .as_object()
        .ok_or("missing infrastructure providers")?;
    let adapters = registry["adapters"]
        .as_object()
        .ok_or("missing infrastructure adapters")?;
    for profile in ["local", "sharded"] {
        let source = PathBuf::from(format!("examples/infrastructure/{profile}.json"));
        let definition = read(&source)?;
        let keys: BTreeSet<_> = definition
            .as_object()
            .ok_or("invalid infrastructure definition")?
            .keys()
            .map(String::as_str)
            .collect();
        if keys != BTreeSet::from(["schema_version", "profile", "providers", "adapters"])
            || definition["schema_version"] != "1"
            || definition["profile"] != "local"
        {
            return Err("unsupported local infrastructure definition".into());
        }
        let selected = definition["providers"]
            .as_object()
            .ok_or("invalid provider selection")?;
        if selected.keys().collect::<BTreeSet<_>>() != providers.keys().collect::<BTreeSet<_>>() {
            return Err("incomplete local provider binding".into());
        }
        let selected_adapters = definition["adapters"]
            .as_array()
            .ok_or("invalid adapter selection")?;
        if selected_adapters != &adapters.keys().map(|key| json!(key)).collect::<Vec<_>>() {
            return Err("incomplete local adapter binding".into());
        }
        let mut components = Vec::new();
        for (name, implementation) in selected {
            components.push(
                providers[name]
                    .get(implementation.as_str().ok_or("invalid implementation")?)
                    .ok_or("unsupported local provider implementation")?,
            );
        }
        components.extend(adapters.values());
        let packages: BTreeSet<_> = components
            .iter()
            .map(|c| c["package"].as_str().ok_or("invalid provider package"))
            .collect::<std::result::Result<_, _>>()?;
        if packages != BTreeSet::from(["local", "sqlite"]) {
            return Err("unsupported infrastructure component closure".into());
        }
        let mut features = BTreeSet::new();
        for component in components {
            for feature in component["features"]
                .as_array()
                .ok_or("invalid infrastructure features")?
            {
                features.insert(
                    feature
                        .as_str()
                        .ok_or("invalid infrastructure feature")?
                        .to_owned(),
                );
            }
        }
        guests(
            tools,
            &["fastgentic-local-infrastructure"],
            &features.into_iter().collect::<Vec<_>>(),
            cancel,
        )?;
        let wat = out.join(format!("{profile}-definition.wat"));
        let data = out.join(format!("{profile}-definition.wasm"));
        execute(
            Command::new(native.join("fastgentic-compiler"))
                .arg("embed-definition")
                .arg(&source)
                .arg(&wat),
            "embed-local-definition",
            300,
            cancel,
        )?;
        let wasm_tools = tools.join(TOOLS[1].1);
        execute(
            Command::new(&wasm_tools)
                .arg("parse")
                .arg(wat)
                .arg("-o")
                .arg(&data),
            "assemble-local-definition",
            300,
            cancel,
        )?;
        let sqlite = Path::new("target/wasm32-wasip3/debug/sqlite-provider.wasm");
        let local = Path::new("target/wasm32-wasip3/debug/local-infrastructure.wasm");
        let output = out.join(format!("{profile}.wasm"));
        execute(
            Command::new(tools.join("wac/bin/wac"))
                .args(["compose", "examples/infrastructure/local.wac", "-o"])
                .arg(&output)
                .arg("--dep")
                .arg(format!("fastgentic:sqlite={}", sqlite.display()))
                .arg("--dep")
                .arg(format!("fastgentic:local={}", local.display()))
                .arg("--dep")
                .arg(format!("fastgentic:data={}", data.display())),
            "compose-real-local-infrastructure",
            300,
            cancel,
        )?;
        execute(
            Command::new(wasm_tools)
                .args(["validate", "--features", "all"])
                .arg(&output),
            "validate-p3-infrastructure",
            300,
            cancel,
        )?;
        write(
            out.join(format!("{profile}.lock.json")),
            &json!({"sqlite":hash(sqlite)?,"local":hash(local)?,"data":hash(&data)?,
            "registry":hash(Path::new("examples/infrastructure/registry.json"))?,"composed":hash(&output)?}),
        )?;
    }
    Ok(())
}
fn artifact(tools: &Path, registry: &Path, name: &str, cancel: &Cancellation) -> Result<Value> {
    let file = format!("{name}.wasm");
    let dest = registry.join(&file);
    execute(
        Command::new(tools.join(if LINUX_CATALOGUE {
            "wasm-tools-1.264.0-x86_64-linux/wasm-tools"
        } else {
            TOOLS[1].1
        }))
        .arg("strip")
        .arg(Path::new("target/wasm32-wasip3/debug").join(&file))
        .arg("-o")
        .arg(&dest),
        "strip-real-registry-guest",
        300,
        cancel,
    )?;
    Ok(json!({"path":file,"sha256":hash(&dest)?,"world":"fastgentic:runtime/application@0.1.0"}))
}
fn register_extensions(tools: &Path, registry: &Path, cancel: &Cancellation) -> Result<()> {
    // Use the reviewed declaration for permissions. Only the runtime
    // descriptor is derived from this source build's stripped P3 component.
    for (name, source) in [
        ("worker", "examples/workers/worker.extension.json"),
        ("knowledge", "examples/knowledge/knowledge.extension.json"),
        ("parallel", "examples/parallel/extension.json"),
    ] {
        let mut declaration = read(source)?;
        if declaration["id"] != format!("fastgentic.{name}@1") {
            return Err("unexpected extension id".into());
        }
        declaration["runtime"] = artifact(tools, registry, &format!("{name}-runtime"), cancel)?;
        write(
            registry.join(format!("{name}.extension.json")),
            &declaration,
        )?;
    }
    Ok(())
}

fn register_catalogue(tools: &Path, registry: &Path, cancel: &Cancellation) -> Result<()> {
    write(
        registry.join("router.json"),
        &artifact(tools, registry, "capability-router", cancel)?,
    )?;
    let validator = artifact(tools, registry, "validate-records", cancel)?;
    for (name, permissions) in [
        (
            "flow",
            vec![
                "invoke:validate",
                "invoke:save",
                "invoke:sql",
                "fs:sql",
                "sql:find_invoice",
                "sql:save_invoice",
            ],
        ),
        (
            "sor",
            vec![
                "invoke:sql",
                "fs:sql",
                "sql:find_invoice",
                "sql:save_invoice",
            ],
        ),
    ] {
        let kind = format!("fastgentic.{name}@1");
        write(
            registry.join(format!("{name}.extension.json")),
            &json!({"id":kind,
            "definition_schema":{"type":"object","required":["kind","config"],"properties":{
                "kind":{"const":kind},"config":{"type":"object"},"input_schema":{"type":"object"},
                "output_schema":{"type":"object"},"effects":{"type":"string"},"permissions":{"type":"array"}},"additionalProperties":false},
            "input_schema":{"type":"object"},"output_schema":{"type":"object"},
            "runtime":artifact(tools,registry,&format!("{name}-runtime"),cancel)?,"lowering":validator,
            "derived_contracts":true,"requires":[],"bindings":{},"effects":if name=="flow" {"calls"}else{"transaction"},
            "execution":"deterministic","permissions":permissions,"conformance":["invoice-intake"]}),
        )?;
    }
    register_extensions(tools, registry, cancel)?;
    Ok(())
}

pub(super) fn installer_catalogue() -> Result<()> {
    catalogue_tools()?;
    build::check_sources()?;
    let cancel = Cancellation::install()?;
    let tools = tools_root()?;
    execute(
        Command::new("cargo").args([NATIVE, "fetch", "--locked"]),
        "fetch-catalogue-lock",
        300,
        &cancel,
    )?;
    guests(
        &tools,
        &[
            "fastgentic-records",
            "fastgentic-router",
            "fastgentic-ai-capabilities",
            "fastgentic-human",
        ],
        &[],
        &cancel,
    )?;
    let out = Path::new("target/installer-catalogue");
    let tmp = tempfile::tempdir_in("target")?;
    register_catalogue(&tools, tmp.path(), &cancel)?;
    if out.try_exists()? {
        if build::catalogue_digest(out)? != build::catalogue_digest(tmp.path())? {
            return Err("choose a fresh catalogue output directory".into());
        }
    } else {
        fs::rename(tmp.path(), out)?;
    }
    println!("{}", build::catalogue_digest(out)?);
    Ok(())
}

fn invoice(tools: &Path, native: &Path, cancel: &Cancellation) -> Result<()> {
    let registry = Path::new("target/pr-06/registry");
    fs::create_dir_all(registry)?;
    guests(
        tools,
        &[
            "fastgentic-records",
            "fastgentic-router",
            "fastgentic-ai-capabilities",
            "fastgentic-human",
        ],
        &[],
        cancel,
    )?;
    let compiler = native.join("fastgentic-compiler");
    let before = hash(&compiler)?;
    register_catalogue(tools, registry, cancel)?;
    for (example, destination) in [
        ("invoice", "application"),
        ("workers", "worker-proof"),
        ("knowledge", "knowledge-proof"),
    ] {
        execute(
            Command::new(&compiler)
                .arg("build")
                .arg(format!("examples/{example}/application.json"))
                .arg(registry)
                .arg(Path::new("target/pr-06").join(destination)),
            &format!("compose-real-{example}-application"),
            600,
            cancel,
        )?;
    }
    // Put the record module before the flow. A canonical export sorts the
    // capability names differently, but must compose to identical bytes.
    let scratch = tempfile::tempdir()?;
    let mut split = read("examples/invoice/application.json")?;
    let record = split["capabilities"]
        .as_object_mut()
        .and_then(|caps| caps.remove("save"))
        .ok_or("missing invoice record fixture")?;
    split["$include"] = json!(["records.json"]);
    write(
        scratch.path().join("records.json"),
        &json!({"capabilities":{"save":record}}),
    )?;
    let entry = scratch.path().join("application.json");
    write(&entry, &split)?;
    let rebuilt = scratch.path().join("compiled");
    execute(
        Command::new(&compiler)
            .arg("build")
            .arg(entry)
            .arg(registry)
            .arg(&rebuilt),
        "verify-modular-composition",
        600,
        cancel,
    )?;
    for file in ["definition.json", "application.wasm"] {
        if hash(&rebuilt.join(file))? != hash(&Path::new("target/pr-06/application").join(file))? {
            return Err(format!("modular composition changed {file}").into());
        }
    }
    if hash(&compiler)? != before {
        return Err("generic compiler changed while registering providers".into());
    }
    Ok(())
}
fn template(source: &Path, dest: &Path, registry: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(source)? {
        let source = entry?.path();
        if source
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            copy(
                &source,
                dest.join(source.file_name().ok_or("invalid template name")?),
            )?;
        }
    }
    copy(source.join("statements"), dest.join("statements"))?;
    copy(registry, dest.join("registry"))?;
    let registration = dest.join("registry/sor.extension.json");
    let mut manifest = read(&registration)?;
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(dest.join("statements"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "sql") {
            names.insert(format!(
                "sql:{}",
                path.file_stem()
                    .ok_or("invalid statement")?
                    .to_string_lossy()
            ));
        }
    }
    let mut grants = vec!["invoke:sql".to_owned(), "fs:sql".to_owned()];
    grants.extend(names);
    manifest["permissions"] = json!(grants);
    write(registration, &manifest)?;
    rusqlite::Connection::open(dest.join("seed.sqlite"))?
        .execute_batch(&fs::read_to_string(source.join("schema.sql"))?)?;
    Ok(())
}
fn assemble_source(out: &Path, native: &Path, tools: &Path, version: &str) -> Result<()> {
    fs::create_dir(out)?;
    let lib = out.join("libexec/fastgentic");
    for name in ["fastgentic-host", "fastgentic-compiler"] {
        copy(native.join(name), lib.join(name))?;
    }
    copy(native.join("fastgentic"), out.join("bin/fastgentic"))?;
    for (_, path) in TOOLS {
        copy(tools.join(path), lib.join("tools").join(path))?;
    }
    for name in ["local.wac", "local.json", "resource-policy.json"] {
        copy(
            Path::new("examples/infrastructure").join(name),
            lib.join(name),
        )?;
    }
    for (name, source) in [
        ("local", "local-infrastructure"),
        ("sqlite", "sqlite-provider"),
    ] {
        copy(
            format!("target/wasm32-wasip3/debug/{source}.wasm"),
            lib.join(format!("{name}.wasm")),
        )?;
    }
    copy("target/pr-06/registry", lib.join("registry"))?;
    copy("deployment/profiles.json", lib.join("profiles.json"))?;
    for (source, name) in [
        ("examples/embedded-react/app.jsx", "app.jsx"),
        ("examples/embedded-react/index.html", "index.html"),
        (
            "examples/embedded-react-native/NativeApp.jsx",
            "NativeApp.jsx",
        ),
        (
            "examples/embedded-react-native/StarterApp.jsx",
            "StarterApp.jsx",
        ),
        ("sdk/babel.config.js", "babel.config.js"),
    ] {
        copy(source, lib.join("sdk").join(name))?;
    }
    for example in ["onboarding", "invoice", "workers", "knowledge"] {
        let statements = Path::new("examples").join(example).join("statements");
        if statements.is_dir() {
            copy(
                statements,
                lib.join("examples").join(example).join("statements"),
            )?;
        }
        for name in ["application.json", "input.json", "example.json"] {
            let path = Path::new("examples").join(example).join(name);
            if path.is_file() {
                copy(path, lib.join("examples").join(example).join(name))?;
            }
        }
    }
    build::record_templates(&lib, Path::new("examples"))?;
    for source in [
        Path::new("examples/travel"),
        Path::new("examples/house-buying/buyerfunding"),
    ] {
        template(
            source,
            &lib.join("examples")
                .join(source.file_name().ok_or("invalid example")?),
            &lib.join("registry"),
        )?;
    }
    copy("LICENSE", out.join("LICENSE"))?;
    build::notices(&out.join("notices"), MAC)?;
    for entry in fs::read_dir(tools.join("wasm-tools-1.264.0-aarch64-macos"))? {
        let path = entry?.path();
        if path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("LICENSE"))
        {
            copy(
                &path,
                out.join("notices/wasm-tools")
                    .join(path.file_name().ok_or("invalid licence")?),
            )?;
        }
    }
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cargo")))
        .ok_or("missing Cargo registry location")?;
    let mut found = false;
    for entry in fs::read_dir(cargo_home.join("registry/src"))? {
        let license = entry?.path().join("wac-cli-0.12.0/LICENSE");
        if license.is_file() {
            copy(license, out.join("notices/wac/LICENSE"))?;
            found = true;
            break;
        }
    }
    if !found {
        return Err("pinned WAC licence is missing".into());
    }
    let mut files = BTreeMap::new();
    build::inventory(out, out, &mut files)?;
    write(
        out.join("inventory.json"),
        &json!({"platform":"macos-arm64","version":version,"cargo_lock":hash(Path::new("Cargo.lock"))?,"files":files}),
    )
}
pub(super) fn bootstrap(out: &Path, offline: bool) -> Result<()> {
    mac()?;
    let root = std::env::current_dir()?.canonicalize()?;
    let commit = fingerprints::current_commit(&root)?;
    let source_inputs = fingerprints::fingerprint_at(&root, fingerprints::Group::Source, &commit)?;
    build::check_sources()?;
    let cancel = Cancellation::install()?;
    let tools = tools_root()?;
    let out = std::path::absolute(out)?;
    if out.try_exists()? {
        return Err(
            "choose a new source bundle directory; existing state is never replaced".into(),
        );
    }
    if !offline {
        execute(
            Command::new("cargo").args([NATIVE, "fetch", "--locked"]),
            "fetch-source-lock",
            300,
            &cancel,
        )?;
    }
    // Match qualify-engines.yml. Building the CLI in the same Cargo invocation
    // unifies serde_json/preserve_order into the compiler. Included modules
    // can then change WAC node numbering compared with a canonical export.
    for (stage, packages) in [
        ("build-source-cli", &["fastgentic"][..]),
        (
            "build-source-native-runtime",
            &["fastgentic-host", "fastgentic-compiler"][..],
        ),
    ] {
        let mut command = Command::new("cargo");
        command
            .args([
                NATIVE,
                "build",
                "--release",
                "--locked",
                "--offline",
                "--jobs",
                "4",
            ])
            .env("CARGO_TARGET_DIR", "target");
        for package in packages {
            command.args(["-p", package]);
        }
        execute(&mut command, stage, 1800, &cancel)?;
    }
    let native = root.join("target/release");
    guests(&tools, &["fastgentic-local-infrastructure"], &[], &cancel)?;
    infrastructure(&tools, &native, &cancel)?;
    invoice(&tools, &native, &cancel)?;
    let metadata: Value = serde_json::from_slice(&capture(Command::new("cargo").args([
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version",
        "1",
    ]))?)?;
    let version = metadata["packages"]
        .as_array()
        .and_then(|packages| {
            packages
                .iter()
                .find(|package| package["name"] == "fastgentic")
        })
        .and_then(|package| package["version"].as_str())
        .ok_or("missing CLI version")?;
    assemble_source(&out, &native, &tools, version)?;
    write(
        out.join("runtime.json"),
        &json!({"schema_version":1,"kind":"local-source-qualification","platform":"macos-arm64",
        "binaries":{"fastgentic-host":hash(&out.join("libexec/fastgentic/fastgentic-host"))?,"fastgentic-compiler":hash(&out.join("libexec/fastgentic/fastgentic-compiler"))?},
        "cargo_lock":hash(Path::new("Cargo.lock"))?,"source_commit":commit,"source_inputs_sha256":source_inputs}),
    )?;
    execute(
        Command::new(out.join("bin/fastgentic")).arg("doctor"),
        "qualify-source-bundle-doctor",
        120,
        &cancel,
    )?;
    if fingerprints::current_commit(&root)? != commit
        || fingerprints::fingerprint_at(&root, fingerprints::Group::Source, &commit)?
            != source_inputs
    {
        return Err("source checkout changed during construction; bundle is not qualified".into());
    }
    println!(
        "{}",
        json!({"stage":"source-bootstrap","passed":true,"output":out,"historical_release_required":false})
    );
    Ok(())
}
