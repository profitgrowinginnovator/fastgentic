use super::*;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
fn seed(target: &str, temp: &Path) -> Result<PathBuf> {
    let expected = match target {
        MAC => "9a42a13672c80f1918fa4344541295bec6cdf5d760d9268ed586ca248380683d",
        LINUX => "7c71164c15adf3b1cb1a82f0931df796ebfabe776e163dab144585a82b99790b",
        _ => return Err("unknown seed".into()),
    };
    let out = temp.join(target);
    fs::create_dir(&out)?;
    let zip = out.join("seed");
    fetch(
        &format!("https://github.com/{REPO}/releases/download/v0.1.0/fastgentic-{target}"),
        &zip,
        128 << 20,
    )?;
    if hash(&zip)? != expected {
        return Err("qualified seed checksum mismatch".into());
    }
    let mut archive = zip::ZipArchive::new(fs::File::open(zip)?)?;
    let payload = archive.by_name("payload.tgz")?;
    let mut root = None;
    for e in tar::Archive::new(GzDecoder::new(payload)).entries()? {
        let mut e = e?;
        let path = e.path()?.into_owned();
        if !path.components().all(|c| {
            matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        }) {
            return Err("invalid seed path".into());
        }
        if e.header().entry_type().is_file() && path.ends_with("libexec/fastgentic/fastgentic-host")
        {
            root = path.parent().map(|p| out.join(p));
        }
        if !e.header().entry_type().is_dir() && !e.header().entry_type().is_file() {
            return Err("unsupported seed member".into());
        }
        if !e.unpack_in(&out)? {
            return Err("invalid seed member".into());
        }
    }
    root.ok_or_else(|| "seed missing host".into())
}
pub(super) fn notices(dest: &Path, triple: &str) -> Result<()> {
    let meta: Value = serde_json::from_slice(&capture(Command::new("cargo").args([
        "metadata",
        "--offline",
        "--locked",
        "--format-version",
        "1",
        "--filter-platform",
        triple,
    ]))?)?;
    write_notices(dest, &meta)
}

pub(super) fn rig_notices(dest: &Path) -> Result<()> {
    let triple = if cfg!(target_os = "linux") {
        LINUX
    } else {
        MAC
    };
    let mut cargo = Command::new("cargo");
    if let Some(root) = std::env::var_os("FASTGENTIC_PROVIDER_RUSTUP_HOME") {
        cargo.env("RUSTUP_HOME", root);
    } else if let Some(root) = std::env::var_os("P3_DEV_ROOT") {
        cargo.env("RUSTUP_HOME", PathBuf::from(root).join("rustup"));
    }
    let meta: Value = serde_json::from_slice(&capture(cargo.args([
        "+nightly-2026-12-05",
        "metadata",
        "--offline",
        "--locked",
        "--format-version",
        "1",
        "--filter-platform",
        triple,
        "--manifest-path",
        "spikes/rig-workers/Cargo.toml",
        "--features",
        "http-tls",
    ]))?)?;
    write_notices(dest, &meta)
}

fn write_notices(dest: &Path, meta: &Value) -> Result<()> {
    let mut packages = BTreeMap::new();
    let mut todo = Vec::new();
    for p in meta["packages"].as_array().ok_or("missing packages")? {
        let id = p["id"].as_str().ok_or("missing package id")?;
        if matches!(
            p["name"].as_str(),
            Some(
                "fastgentic"
                    | "fastgentic-rig-p3-probe"
                    | "fastgentic-host"
                    | "fastgentic-compiler"
                    | "fastgentic-local-infrastructure"
                    | "fastgentic-sqlite-provider"
                    | "fastgentic-records"
                    | "fastgentic-router"
                    | "fastgentic-release-installer"
                    | "fastgentic-ingress"
            )
        ) {
            todo.push(id);
        }
        packages.insert(id, p);
    }
    if todo.is_empty() {
        return Err("no matching notice roots".into());
    }
    let mut deps = BTreeMap::new();
    for n in meta["resolve"]["nodes"]
        .as_array()
        .ok_or("missing dependency resolution")?
    {
        deps.insert(n["id"].as_str().ok_or("missing node")?, &n["dependencies"]);
    }
    let mut seen = BTreeSet::new();
    while let Some(id) = todo.pop() {
        if seen.insert(id) {
            for d in deps[id].as_array().ok_or("invalid dependencies")? {
                todo.push(d.as_str().ok_or("invalid dependency")?);
            }
        }
    }
    let mut list = Vec::new();
    fs::create_dir_all(dest)?;
    for id in seen {
        let p = packages[id];
        if p["source"].is_null() {
            continue;
        }
        list.push(json!({"name":p["name"],"version":p["version"],"license":p["license"],"source":p["source"]}));
        let dir = Path::new(p["manifest_path"].as_str().ok_or("missing manifest")?)
            .parent()
            .ok_or("invalid manifest")?;
        let dst = dest.join(format!(
            "{}-{}",
            p["name"].as_str().unwrap(),
            p["version"].as_str().unwrap()
        ));
        for e in fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().to_ascii_uppercase();
            if ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"]
                .iter()
                .any(|s| name.starts_with(s))
                && e.path().is_file()
            {
                copy(e.path().canonicalize()?, dst.join(e.file_name()))?;
            }
        }
    }
    write(dest.join("packages.json"), &json!(list))
}
pub(super) fn inventory(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, String>,
) -> Result<()> {
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            inventory(root, &p, files)?
        } else {
            files.insert(
                p.strip_prefix(root)?.to_string_lossy().replace('\\', "/"),
                hash(&p)?,
            );
        }
    }
    Ok(())
}
pub(super) fn catalogue_digest(root: &Path) -> Result<String> {
    let mut inventory = BTreeMap::new();
    for file in [
        "router.json",
        "sqlite-provider.wasm",
        "capability-router.wasm",
        "validate-records.wasm",
    ] {
        let p = root.join(file);
        let meta = p.symlink_metadata()?;
        if !meta.is_file()
            || meta.len() == 0
            || meta.len()
                > if file == "router.json" {
                    1 << 20
                } else {
                    32 << 20
                }
        {
            return Err("invalid catalogue tool".into());
        }
        inventory.insert(file.to_owned(), hash(&p)?);
    }
    let router = read(root.join("router.json"))?;
    if router["path"] != "capability-router.wasm"
        || router["sha256"] != inventory["capability-router.wasm"]
    {
        return Err("catalogue router mismatch".into());
    }
    for name in ["flow", "sor", "worker", "knowledge", "parallel"] {
        let wasm = format!("{name}-runtime.wasm");
        let manifest = format!("{name}.extension.json");
        for file in [&wasm, &manifest] {
            let path = root.join(file);
            let metadata = path.symlink_metadata()?;
            if !metadata.is_file()
                || metadata.len() == 0
                || metadata.len() > if file == &manifest { 1 << 20 } else { 32 << 20 }
            {
                return Err("invalid catalogue input".into());
            }
            inventory.insert(file.clone(), hash(&path)?);
        }
        let declaration = read(root.join(&manifest))?;
        if matches!(name, "sor" | "flow")
            && (declaration["lowering"]["path"] != "validate-records.wasm"
                || declaration["lowering"]["sha256"] != inventory["validate-records.wasm"])
        {
            return Err("catalogue validator mismatch".into());
        }
        if declaration["id"] != format!("fastgentic.{name}@1")
            || declaration["runtime"]["path"] != wasm
            || declaration["runtime"]["sha256"] != inventory[&wasm]
        {
            return Err("catalogue declaration and component differ".into());
        }
    }
    if fs::read_dir(root)?.count() != inventory.len() {
        return Err("unexpected catalogue file".into());
    }
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&inventory)?)))
}

fn assemble(
    target: &str,
    version: &str,
    base: &Path,
    pins: &Value,
    tools: &Path,
    release: &Path,
) -> Result<PathBuf> {
    let suffix = std::env::consts::EXE_SUFFIX;
    let lib = release.join("libexec/fastgentic");
    fs::create_dir_all(&lib)?;
    let native = Path::new("target/release");
    copy(
        native.join(format!("fastgentic{suffix}")),
        release.join(format!("bin/fastgentic{suffix}")),
    )?;
    for kind in ["host", "compiler"] {
        engines::install(pins, target, kind, &lib)?;
    }
    let cloud = lib.join("cloud/linux-amd64");
    engines::install(pins, LINUX, "host", &cloud)?;
    let mut cloud_pins = BTreeMap::new();
    for (name, src) in [
        ("fastgentic-host", cloud.join("fastgentic-host")),
        (
            "fastgentic-ingress",
            PathBuf::from("target/cloud-tools/fastgentic-ingress"),
        ),
    ] {
        let mut header = [0; 20];
        fs::File::open(&src)?.read_exact(&mut header)?;
        if &header[..6] != b"\x7fELF\x02\x01" || header[18..20] != [62, 0] {
            return Err("invalid Linux amd64 cloud tool".into());
        }
        let digest = hash(&src)?;
        if name == "fastgentic-ingress" {
            copy(src, cloud.join(name))?;
        }
        cloud_pins.insert(name, digest);
    }
    write(cloud.join("pins.json"), &json!(cloud_pins))?;
    for (name, dest) in TOOLS {
        copy(
            tools.join(format!("{name}{suffix}")),
            lib.join("tools").join(format!("{dest}{suffix}")),
        )?;
    }
    for name in ["local.wac", "local.json", "resource-policy.json"] {
        copy(
            Path::new("examples/infrastructure").join(name),
            lib.join(name),
        )?;
    }
    copy(base.join("local.wasm"), lib.join("local.wasm"))?;
    let extensions = Path::new("target/installer-catalogue");
    let expected = std::env::var("FASTGENTIC_CATALOGUE_SHA256")?;
    if catalogue_digest(extensions)? != expected {
        return Err("installer catalogue digest mismatch".into());
    }
    // SQLite must implement the same record plans as the packaged catalogue.
    // The bootstrap installer predates typed migrations.
    for entry in fs::read_dir(extensions)? {
        let entry = entry?;
        let dest = if entry.file_name() == "sqlite-provider.wasm" {
            lib.join("sqlite.wasm")
        } else {
            lib.join("registry").join(entry.file_name())
        };
        copy(entry.path(), dest)?;
    }
    copy("deployment/profiles.json", lib.join("profiles.json"))?;
    for (src, dest) in [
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
        copy(src, lib.join("sdk").join(dest))?;
    }
    build::starter_templates(&lib, Path::new("examples"))?;
    build::record_templates(&lib, Path::new("examples"))?;
    package_planned_template(&lib, Path::new("examples/house-buying/buyerfunding"))?;
    copy("LICENSE", release.join("LICENSE"))?;
    notices(&release.join("notices"), target)?;
    let seed_notices = base
        .parent()
        .and_then(Path::parent)
        .ok_or("invalid seed")?
        .join("notices");
    for name in ["wac", "wasm-tools"] {
        copy(seed_notices.join(name), release.join("notices").join(name))?;
    }
    if matches!(target, MAC | LINUX) {
        let providers = Path::new("target/native-providers");
        for tool in ["pmd", "rig-adapter"] {
            copy(providers.join(tool), lib.join(tool))?;
        }
        copy(
            "scripts/demos/licenses/pmd-MIT.txt",
            release.join("notices/pmd-MIT.txt"),
        )?;
        rig_notices(&release.join("notices/rig"))?;
    }
    let mut files = BTreeMap::new();
    inventory(release, release, &mut files)?;
    write(
        release.join("inventory.json"),
        &json!({"platform":target,"version":version,"cargo_lock":hash(Path::new("Cargo.lock"))?,"files":files}),
    )?;
    let path = release.with_extension("tar.gz");
    let gz = GzEncoder::new(fs::File::create(&path)?, Compression::default());
    let mut tar = tar::Builder::new(gz);
    tar.append_dir_all(".", release)?;
    tar.into_inner()?.finish()?;
    Ok(path)
}

// Only this approved Windows ownership overlay may differ from the frozen engine.
const WINDOWS_FILES: [&str; 2] = [
    "crates/kernel/src/filesystem.rs",
    "crates/kernel/src/filesystem/windows.rs",
];

fn verify_windows_overlay() -> Result<()> {
    let pins = read("scripts/binstall/windows-engine.json")?;
    if pins
        .as_object()
        .is_none_or(|obj| obj.len() != WINDOWS_FILES.len())
    {
        return Err("invalid Windows engine overlay inventory".into());
    }
    for path in WINDOWS_FILES {
        // Read Git bytes so checkout CRLF conversion cannot change a qualified input.
        let bytes = capture(Command::new("git").args(["show", &format!("HEAD:{path}")]))?;
        if pins[path] != hex::encode(Sha256::digest(&bytes)) {
            return Err(format!("Windows engine source pin differs for {path}").into());
        }
    }
    Ok(())
}

fn restore_native_toolchain(work: &Path, target: &str) -> Result<PathBuf> {
    let pins = read("scripts/binstall/v0.2.0-tool-installers.json")?;
    let installer = Path::new("target/qualified-tool-installer")
        .join(format!("fastgentic{}", std::env::consts::EXE_SUFFIX));
    if pins[target] != hash(&installer)? {
        return Err(format!("restore the signed v0.2.0 installer for {target}").into());
    }
    let cache = work.join("tool-cache");
    fs::create_dir(&cache)?;
    run(Command::new(installer)
        .arg("--version")
        .env("XDG_CACHE_HOME", &cache)
        .env("LOCALAPPDATA", &cache))?;
    let mut pending = vec![cache];
    let mut roots = Vec::new();
    while let Some(dir) = pending.pop() {
        if dir.ends_with("libexec/fastgentic") {
            roots.push(dir);
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    if roots.len() != 1 {
        return Err("expected one verified Fastgentic release".into());
    }
    Ok(roots.remove(0))
}

// The source examples rebuild their optional P3 components. Stock release inputs
// remain the independently checksum-verified seed; never infer their identity from source alone.
fn verify_guest_sources() -> Result<()> {
    let pins = read("scripts/binstall/guest-source.json")?;
    let files = pins["files"]
        .as_object()
        .ok_or("missing guest source inventory")?;
    let listed = String::from_utf8(capture(Command::new("git").args([
        "ls-tree",
        "-r",
        "--name-only",
        "HEAD",
        "components",
        "crates/provider-contracts/Cargo.toml",
        "crates/provider-contracts/src",
    ]))?)?;
    let paths: BTreeSet<&str> = listed.lines().collect();
    if paths != files.keys().map(String::as_str).collect() {
        return Err("guest source inventory differs; qualify and refresh its explicit pins".into());
    }
    for path in paths {
        let bytes = capture(Command::new("git").args(["show", &format!("HEAD:{path}")]))?;
        if files[path] != hex::encode(Sha256::digest(bytes)) {
            return Err(format!("guest source digest mismatch: {path}").into());
        }
    }
    Ok(())
}

pub(super) fn check_sources() -> Result<()> {
    engines::check_sources()?;
    verify_guest_sources()?;
    verify_windows_overlay()?;
    println!("{}", json!({"stage":"qualified-source-pins","passed":true}));
    Ok(())
}

pub(super) fn build(target: &str, version: &str) -> Result<()> {
    if !TARGETS.contains(&target) {
        return Err("unsupported release target".into());
    }
    // Publish the checked-in CLI version; never rewrite manifests while packaging.
    let metadata: Value = serde_json::from_slice(&capture(Command::new("cargo").args([
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version",
        "1",
    ]))?)?;
    let package = metadata["packages"]
        .as_array()
        .and_then(|packages| {
            packages
                .iter()
                .find(|package| package["name"] == "fastgentic")
        })
        .ok_or("CLI package absent from Cargo metadata")?;
    if package["version"] != version {
        return Err(
            "release version must match the checked-in CLI Cargo.toml and Cargo.lock".into(),
        );
    }
    let host = String::from_utf8(capture(Command::new("rustc").arg("-vV"))?)?;
    if !host.lines().any(|s| s == format!("host: {target}")) {
        return Err("release build must run on its native target".into());
    }
    check_sources()?;
    let tmp = tempfile::tempdir()?;
    let work = tmp.path();
    let pins = engines::pins()?;
    let base = seed(if target == LINUX { LINUX } else { MAC }, work)?;
    run(Command::new("cargo").args(["build", "--locked", "--release", "-p", "fastgentic"]))?;
    let native = Path::new("target/release");
    let suffix = std::env::consts::EXE_SUFFIX;
    let tools = work.join("tools/bin");
    fs::create_dir_all(&tools)?;
    if matches!(target, MAC | LINUX) {
        for (name, path) in TOOLS {
            copy(base.join("tools").join(path), tools.join(name))?;
        }
    } else {
        let lib = restore_native_toolchain(work, target)?;
        for (name, path) in TOOLS {
            copy(
                lib.join("tools").join(format!("{path}{suffix}")),
                tools.join(format!("{name}{suffix}")),
            )?;
        }
    }
    run(Command::new("cargo").args(["fetch", "--locked"]))?;
    let release = work.join("bundle");
    let payload = assemble(target, version, &base, &pins, &tools, &release)?;
    let expected = hash(&payload)?;
    let mut paths = vec![format!("bin/fastgentic{suffix}"), "inventory.json".into()];
    for tool in [
        "fastgentic-compiler",
        "fastgentic-host",
        "tools/wac/bin/wac",
        "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools",
    ] {
        paths.push(format!("libexec/fastgentic/{tool}{suffix}"));
    }
    paths.push("libexec/fastgentic/local.wac".into());
    if matches!(target, MAC | LINUX) {
        for name in ["pmd", "rig-adapter"] {
            paths.push(format!("libexec/fastgentic/{name}"));
        }
    }
    let runtime_pins = paths
        .iter()
        .map(|path| Ok(format!("{}={path}", hash(&release.join(path))?)))
        .collect::<Result<Vec<_>>>()?
        .join(";");
    run(Command::new("cargo")
        .args([
            "build",
            "--release",
            "--locked",
            "-p",
            "fastgentic-release-installer",
        ])
        .env("FASTGENTIC_RUNTIME_PINS", runtime_pins)
        .env("RELEASE_ARCHIVE", &payload)
        .env("RELEASE_SHA256", expected))?;
    let output = std::path::absolute(format!("dist/main/fastgentic-{target}{suffix}"))?;
    copy(
        native.join(format!("fastgentic-release-installer{suffix}")),
        &output,
    )?;
    inspect::inspect("archive", &payload, Some(&output))?;
    if target == LINUX {
        run(Command::new("bash")
            .arg("scripts/distribution/clean-linux.sh")
            .arg(&output)
            .arg(&release)
            .env("FASTGENTIC_DISTRIBUTION", std::env::current_exe()?))?;
    }
    run(Command::new(&output).arg("--version"))?;
    run(Command::new(&output).arg("doctor"))?;
    let project = work.join("starter");
    run(Command::new(&output).arg("init").arg(&project))?;
    run(Command::new(&output)
        .args(["build", "application.json", "-o", "application.wasm"])
        .current_dir(&project))?;
    run(Command::new(&output)
        .args(["test", "application.json"])
        .current_dir(project))?;
    let evidence = Path::new("dist/qualification");
    fs::create_dir_all(evidence)?;
    write(
        evidence.join(format!("engines-{target}.json")),
        &json!({
            "target":target, "frozen_commit":engines::source()?, "workflow_run":pins["workflow_run"],
            "cloud_host":hash(&release.join("libexec/fastgentic/cloud/linux-amd64/fastgentic-host"))?,
            "windows_overlay": if cfg!(windows) {read("scripts/binstall/windows-engine.json")?} else {Value::Null},
            "host":hash(&release.join("libexec/fastgentic").join(format!("fastgentic-host{suffix}")))?,
            "compiler":hash(&release.join("libexec/fastgentic").join(format!("fastgentic-compiler{suffix}")))?
        }),
    )
}

#[cfg(test)]
mod catalogue_tests {
    use super::*;
    #[test]
    fn binds_every_provider_and_declared_runtime_to_the_same_inventory() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        for name in [
            "validate-records.wasm",
            "capability-router.wasm",
            "sqlite-provider.wasm",
        ] {
            fs::write(root.join(name), b"fixture")?;
        }
        write(
            root.join("router.json"),
            &json!({"path":"capability-router.wasm","sha256":hash(&root.join("capability-router.wasm"))?}),
        )?;
        for name in ["flow", "sor", "worker", "knowledge", "parallel"] {
            let wasm = format!("{name}-runtime.wasm");
            fs::write(root.join(&wasm), b"non-executed fixture")?;
            write(
                root.join(format!("{name}.extension.json")),
                &json!({
                    "id":format!("fastgentic.{name}@1"),
                    "lowering":{"path":"validate-records.wasm","sha256":hash(&root.join("validate-records.wasm"))?},
                    "runtime":{"path":wasm,"sha256":hash(&root.join(&wasm))?}
                }),
            )?;
        }
        let expected = catalogue_digest(root)?;
        fs::write(root.join("sqlite-provider.wasm"), b"other provider")?;
        assert_ne!(catalogue_digest(root)?, expected);
        fs::write(root.join("sqlite-provider.wasm"), b"fixture")?;
        let manifest = root.join("worker.extension.json");
        let mut declaration = read(&manifest)?;
        declaration["permissions"] = json!(["changed"]);
        write(&manifest, &declaration)?;
        assert_ne!(catalogue_digest(root)?, expected);
        fs::write(root.join("unknown"), "extra")?;
        assert!(catalogue_digest(root).is_err());
        fs::remove_file(root.join("unknown"))?;
        fs::write(root.join("knowledge-runtime.wasm"), "changed")?;
        assert!(catalogue_digest(root).is_err());
        Ok(())
    }
}

/// Record templates carry only reviewed JSON. Installed projects derive their
/// private compiler registry from the pinned catalogue at initialization.
pub(super) fn record_templates(lib: &Path, examples: &Path) -> Result<()> {
    let templates = read(examples.join("record-templates.json"))?;
    for (name, entry) in templates.as_object().ok_or("missing record templates")? {
        let app = Path::new(entry["application"].as_str().ok_or("missing application")?);
        if name.is_empty()
            || !name.bytes().all(|c| c.is_ascii_alphanumeric())
            || !app
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            || app.extension().is_none_or(|ext| ext != "json")
            || !entry["example"]["local_plan"].is_object()
            || !entry["input"].is_object()
        {
            return Err("invalid record template".into());
        }
        let dest = lib.join("examples").join(name);
        fs::create_dir(&dest)?;
        copy(examples.join(app), dest.join("application.json"))?;
        if let Some(files) = entry.get("fixtures") {
            for file in files.as_array().ok_or("invalid fixtures")? {
                let file = file.as_str().ok_or("invalid fixture")?;
                let stem = file.strip_suffix(".json").ok_or("invalid fixture")?;
                if stem.is_empty()
                    || !stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    || matches!(stem, "application" | "input" | "example")
                {
                    return Err("invalid fixture name".into());
                }
                copy(examples.join(app).with_file_name(file), dest.join(file))?;
            }
        }
        for file in ["example", "input"] {
            write(dest.join(format!("{file}.json")), &entry[file])?;
        }
    }
    Ok(())
}

#[test]
fn package_record_templates() -> Result<()> {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("examples"))?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    record_templates(dir.path(), &root)?;
    for name in ["invoicev2", "devices", "travel"] {
        let out = dir.path().join("examples").join(name);
        assert_eq!(
            fs::read_dir(&out)?.count(),
            if name == "travel" { 8 } else { 3 }
        );
        let spec = read(out.join("example.json"))?;
        let data = &spec["local_plan"];
        let app = read(out.join("application.json"))?;
        let cap = &app["capabilities"][data["capability"].as_str().unwrap()];
        assert_eq!(
            cap["permissions"][2],
            format!("sql:plan:{}", data["digest"].as_str().unwrap())
        );
        assert!(read(out.join("input.json"))?.is_object());
    }
    assert!(record_templates(dir.path(), &root).is_err());
    Ok(())
}

/// Legacy projects still need their declared reads and writes. Typed setup
/// already belongs to init, so test-only schema scripts stay out of releases.
pub(super) fn starter_templates(lib: &Path, examples: &Path) -> Result<()> {
    for name in ["onboarding", "invoice", "workers", "knowledge"] {
        let source = examples.join(name);
        let dest = lib.join("examples").join(name);
        for file in ["application.json", "input.json", "example.json"] {
            if source.join(file).is_file() {
                copy(source.join(file), dest.join(file))?;
            }
        }
        if !source.join("statements").is_dir() {
            continue;
        }
        let descriptor = read(source.join("example.json"))?;
        if descriptor["statement_source"] == "bindings-v1" {
            continue;
        }
        let capability = descriptor["local_records"]["capability"]
            .as_str()
            .ok_or("missing local record capability")?;
        let app = read(source.join("application.json"))?;
        let record = &app["capabilities"][capability];
        let statements = record["config"]["statements"]
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or("missing record statements")?;
        for statement in statements {
            let id = statement["id"]
                .as_str()
                .ok_or("missing record statement id")?;
            if id.is_empty()
                || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || !record["permissions"]
                    .as_array()
                    .is_some_and(|p| p.contains(&json!(format!("sql:{id}"))))
            {
                return Err("invalid record statement permission".into());
            }
            let file = format!("statements/{id}.sql");
            copy(source.join(&file), dest.join(file))?;
        }
    }
    Ok(())
}

#[test]
fn starter_omits_legacy_setup() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    starter_templates(dir.path(), &root)?;
    let dest = dir.path().join("examples/invoice/statements");
    assert!(!dest.exists());
    assert_eq!(
        read(dir.path().join("examples/invoice/example.json"))?["statement_source"],
        "bindings-v1"
    );
    Ok(())
}

pub(super) fn package_planned_template(lib: &Path, source: &Path) -> Result<()> {
    let dest = lib
        .join("examples")
        .join(source.file_name().ok_or("missing template name")?);
    let registry = lib.join("registry");
    let generated = tempfile::tempdir()?;
    let author = source
        .ancestors()
        .nth(3)
        .ok_or("missing source root")?
        .join("scripts/pr13/stage-record-template.mjs");
    run(Command::new("node")
        .arg(author)
        .arg(source)
        .arg(generated.path()))?;
    fs::create_dir_all(&dest)?;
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
    copy(generated.path().join("statements"), dest.join("statements"))?;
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
        .execute_batch(&fs::read_to_string(generated.path().join("schema.sql"))?)?;
    Ok(())
}

#[test]
fn planned_template_uses_current_record_and_attestation_grants() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let lib = dir.path();
    fs::create_dir(lib.join("registry"))?;
    write(
        lib.join("registry/sor.extension.json"),
        &json!({"permissions":[]}),
    )?;
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/house-buying/buyerfunding");
    package_planned_template(lib, &source)?;
    let out = lib.join("examples/buyerfunding");
    let permissions = read(out.join("registry/sor.extension.json"))?;
    assert_eq!(permissions["permissions"].as_array().unwrap().len(), 13);
    let seed = rusqlite::Connection::open_with_flags(
        out.join("seed.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    assert_eq!(
        seed.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?,
        "ok"
    );
    assert!(!out.join("schema.sql").exists());
    Ok(())
}
