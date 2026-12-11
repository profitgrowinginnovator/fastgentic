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
fn notices(dest: &Path, triple: &str) -> Result<()> {
    let meta: Value = serde_json::from_slice(&capture(Command::new("cargo").args([
        "metadata",
        "--offline",
        "--locked",
        "--format-version",
        "1",
        "--filter-platform",
        triple,
    ]))?)?;
    let mut packages = BTreeMap::new();
    let mut todo = Vec::new();
    for p in meta["packages"].as_array().ok_or("missing packages")? {
        let id = p["id"].as_str().ok_or("missing package id")?;
        if matches!(
            p["name"].as_str(),
            Some(
                "fastgentic"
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
fn inventory(root: &Path, dir: &Path, files: &mut BTreeMap<String, String>) -> Result<()> {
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
fn assemble(
    target: &str,
    version: &str,
    base: &Path,
    linux: &Path,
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
    let pins = read("scripts/binstall/v0.1.0.json")?;
    for name in ["fastgentic-host", "fastgentic-compiler"] {
        let path = native.join(format!("{name}{suffix}"));
        if matches!(target, MAC | LINUX)
            && pins["platforms"][if target == MAC {
                "macos-arm64"
            } else {
                "linux-amd64"
            }][name]
                != hash(&path)?
        {
            return Err("frozen native binary mismatch".into());
        }
        copy(&path, lib.join(path.file_name().unwrap()))?;
    }
    let cloud = lib.join("cloud/linux-amd64");
    let mut cloud_pins = BTreeMap::new();
    for (name, src) in [
        ("fastgentic-host", linux.join("fastgentic-host")),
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
        if name == "fastgentic-host" && pins["platforms"]["linux-amd64"][name] != digest {
            return Err("cloud host digest mismatch".into());
        }
        copy(src, cloud.join(name))?;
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
    for name in ["local.wasm", "sqlite.wasm", "registry"] {
        copy(base.join(name), lib.join(name))?;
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
    for example in ["onboarding", "invoice"] {
        for name in ["application.json", "input.json", "example.json"] {
            let path = Path::new("examples").join(example).join(name);
            if path.is_file() {
                copy(path, lib.join("examples").join(example).join(name))?;
            }
        }
    }
    for source in [
        Path::new("examples/travel"),
        Path::new("examples/conveyancing/buyerfunding"),
    ] {
        let out = lib
            .join("examples")
            .join(source.file_name().ok_or("missing example name")?);
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            if entry.path().extension().is_some_and(|s| s == "json") {
                copy(entry.path(), out.join(entry.file_name()))?;
            }
        }
        copy(source.join("statements"), out.join("statements"))?;
        copy(lib.join("registry"), out.join("registry"))?;
        let reg = out.join("registry/sor.extension.json");
        let mut data = read(&reg)?;
        let mut grants = vec![String::from("invoke:sql"), String::from("fs:sql")];
        let mut names = BTreeSet::new();
        for e in fs::read_dir(out.join("statements"))? {
            let p = e?.path();
            if p.extension().is_some_and(|s| s == "sql") {
                names.insert(format!("sql:{}", p.file_stem().unwrap().to_string_lossy()));
            }
        }
        grants.extend(names);
        data["permissions"] = json!(grants);
        write(reg, &data)?;
        rusqlite::Connection::open(out.join("seed.sqlite"))?
            .execute_batch(&fs::read_to_string(source.join("schema.sql"))?)?;
    }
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

struct WorkspaceVersions(Vec<(&'static str, Vec<u8>)>);
impl Drop for WorkspaceVersions {
    fn drop(&mut self) {
        for (path, original) in self.0.drain(..) {
            if let Err(err) = fs::write(path, original) {
                eprintln!("Could not restore {path}: {err}");
            }
        }
    }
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

pub(super) fn build(target: &str, version: &str) -> Result<()> {
    if !TARGETS.contains(&target) {
        return Err("unsupported release target".into());
    }
    let host = String::from_utf8(capture(Command::new("rustc").arg("-vV"))?)?;
    if !host.lines().any(|s| s == format!("host: {target}")) {
        return Err("release build must run on its native target".into());
    }
    run(Command::new("git").args([
        "diff",
        "--quiet",
        "--exit-code",
        BASE,
        "HEAD",
        "--",
        "wit",
        "crates/kernel",
        "crates/compiler",
        "crates/host",
        "crates/contracts",
        "scripts/build-invoice.py",
        ":(exclude)crates/kernel/src/filesystem.rs",
        ":(exclude)crates/kernel/src/filesystem/windows.rs",
    ]))?;
    verify_guest_sources()?;
    verify_windows_overlay()?;
    let tmp = tempfile::tempdir()?;
    let work = tmp.path();
    let mac = if target == LINUX {
        None
    } else {
        Some(seed(MAC, work)?)
    };
    let linux = seed(LINUX, work)?;
    let base = mac.as_deref().unwrap_or(&linux);
    // Build the operator CLI at the public version in a disposable CI checkout.
    let mut originals = WorkspaceVersions(Vec::new());
    for path in ["Cargo.toml", "Cargo.lock"] {
        let bytes = fs::read(path)?;
        let s = std::str::from_utf8(&bytes)?;
        let old = "name = \"fastgentic\"\nversion = \"0.1.0\"";
        let s = s.replace("\r\n", "\n");
        if s.matches(old).count() != 1 {
            return Err("expected a disposable checkout at workspace version 0.1.0".into());
        }
        originals.0.push((path, bytes));
        fs::write(
            path,
            s.replace(
                old,
                &format!("name = \"fastgentic\"\nversion = \"{version}\""),
            ),
        )?;
    }
    run(Command::new("cargo").args(["build", "--locked", "--release", "-p", "fastgentic"]))?;
    let native = Path::new("target/release");
    let suffix = std::env::consts::EXE_SUFFIX;
    let tools = work.join("tools/bin");
    fs::create_dir_all(&tools)?;
    if matches!(target, MAC | LINUX) {
        for name in ["fastgentic-host", "fastgentic-compiler"] {
            copy(base.join(name), native.join(name))?;
        }
        for (name, path) in TOOLS {
            copy(base.join("tools").join(path), tools.join(name))?;
        }
    } else {
        let lib = restore_native_toolchain(work, target)?;
        for name in ["fastgentic-host", "fastgentic-compiler"] {
            let file = format!("{name}{suffix}");
            copy(lib.join(&file), native.join(file))?;
        }
        for (name, path) in TOOLS {
            copy(
                lib.join("tools").join(format!("{path}{suffix}")),
                tools.join(format!("{name}{suffix}")),
            )?;
        }
    }
    let pins = read("scripts/binstall/v0.2.0-engines.json")?;
    let receipt = pins["platforms"]
        .as_array()
        .and_then(|rows| rows.iter().find(|v| v["target"] == target))
        .ok_or("missing qualified engine pins")?;
    for kind in ["host", "compiler"] {
        if receipt[kind] != hash(&native.join(format!("fastgentic-{kind}{suffix}")))? {
            return Err(format!("qualified {kind} digest mismatch for {target}").into());
        }
    }
    run(Command::new("cargo").args(["fetch", "--locked"]))?;
    let release = work.join("bundle");
    let payload = assemble(target, version, base, &linux, &tools, &release)?;
    let expected = hash(&payload)?;
    run(Command::new("cargo")
        .args([
            "build",
            "--release",
            "--locked",
            "-p",
            "fastgentic-release-installer",
        ])
        .env("RELEASE_ARCHIVE", &payload)
        .env("RELEASE_SHA256", expected))?;
    let output = std::path::absolute(format!("dist/main/fastgentic-{target}{suffix}"))?;
    copy(
        native.join(format!("fastgentic-release-installer{suffix}")),
        &output,
    )?;
    let python = if cfg!(windows) { "python" } else { "python3" };
    // This invocation is the build-side artifact inspector and never joins the payload.
    run(Command::new(python)
        .args(["scripts/distribution/inspect_payload.py", "archive"])
        .arg(&payload)
        .arg("--embedded-in")
        .arg(&output))?;
    if target == LINUX {
        run(Command::new("bash")
            .arg("scripts/distribution/clean-linux.sh")
            .arg(&output)
            .arg(&release))?;
    }
    run(Command::new(&output).arg("--version"))?;
    run(Command::new(&output).arg("doctor"))?;
    let project = work.join("trip");
    run(Command::new(&output)
        .arg("init")
        .arg(&project)
        .args(["--example", "travel"]))?;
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
            "target":target, "frozen_commit":BASE,
            "windows_overlay": if cfg!(windows) {read("scripts/binstall/windows-engine.json")?} else {Value::Null},
            "host":hash(&native.join(format!("fastgentic-host{suffix}")))?,
            "compiler":hash(&native.join(format!("fastgentic-compiler{suffix}")))?
        }),
    )
}
