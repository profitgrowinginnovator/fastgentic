use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

fn asset_names() -> Vec<String> {
    TARGETS
        .iter()
        .map(|target| {
            format!(
                "fastgentic-{target}{}",
                if target.contains("windows") {
                    ".exe"
                } else {
                    ""
                }
            )
        })
        .collect()
}
fn verify(file: &Path, sig: &Path) -> Result<()> {
    run(Command::new("minisign")
        .args(["-V", "-p", "scripts/binstall/release.pub", "-m"])
        .arg(file)
        .arg("-x")
        .arg(sig))
}
fn verification_readme(source: Option<&str>, prepare_only: bool) -> Result<Option<Vec<u8>>> {
    let Some(source) = source else {
        return Ok(None);
    };
    if !prepare_only
        || !matches!(source.len(), 40 | 64)
        || !source
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(
            "an immutable published source is allowed only for read-only verification".into(),
        );
    }
    let bytes = capture(Command::new("git").args([
        "show",
        "--no-ext-diff",
        "--no-textconv",
        &format!("{source}:README.md"),
    ]))?;
    if bytes.len() > 1 << 20 {
        return Err("published README exceeds its byte budget".into());
    }
    Ok(Some(bytes))
}

fn prepare(
    version: &str,
    dist: &Path,
    output: &Path,
    published_readme: Option<&[u8]>,
) -> Result<()> {
    let public = fs::read_to_string("scripts/binstall/release.pub")?;
    let public = public
        .lines()
        .last()
        .ok_or("missing release verification key")?;
    let mut assets = BTreeMap::new();
    for (target, name) in TARGETS.iter().zip(asset_names()) {
        let file = dist.join(&name);
        verify(&file, &dist.join(format!("{name}.sig")))?;
        assets.insert(*target,json!({"sha256":hash(&file)?,"size":file.metadata()?.len(),"url":format!("https://github.com/{REPO}/releases/download/v{version}/{name}")}));
    }
    render_crate(version, output, public, &assets, published_readme, false)
}

fn render_crate(
    version: &str,
    output: &Path,
    public: &str,
    assets: &BTreeMap<&str, Value>,
    published_readme: Option<&[u8]>,
    development: bool,
) -> Result<()> {
    let src = output.join("src");
    fs::create_dir_all(&src)?;
    write(src.join("assets.json"), &json!(assets))?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    copy(
        root.join("scripts/distribution/source.rs"),
        src.join("main.rs"),
    )?;
    copy(
        root.join("crates/release-installer/src/cache.rs"),
        src.join("cache.rs"),
    )?;
    copy(root.join("LICENSE"), output.join("LICENSE"))?;
    if let Some(readme) = published_readme {
        fs::write(output.join("README.md"), readme)?;
    } else {
        copy("README.md", output.join("README.md"))?;
    }
    fs::write(
        output.join("build.rs"),
        "fn main() { println!(\"cargo:rustc-env=FASTGENTIC_TARGET={}\", std::env::var(\"TARGET\").unwrap()); }\n",
    )?;
    let manifest = include_str!("../../../scripts/distribution/source.Cargo.toml.in")
        .replace("@VERSION@", version)
        .replace("@PUBLIC_KEY@", public);
    let manifest = if development {
        manifest
            .replace("name = \"fastgentic\"", "name = \"fastgentic-dev\"")
            .replace(
                "Fastgentic signed WASI application runtime",
                "Fastgentic experimental CLI for development only",
            )
            .replace("/download/v{ version }/", "/download/dev-v{ version }/")
    } else {
        manifest
    };
    fs::write(output.join("Cargo.toml"), manifest)?;
    Ok(())
}
fn serve_asset(
    mut stream: std::net::TcpStream,
    dist: &Path,
    allowed: &BTreeSet<String>,
) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut line = String::new();
    let mut request = BufReader::new((&stream).take(16384));
    if request.read_line(&mut line).is_err() {
        return Ok(());
    }
    let mut header = String::new();
    while !matches!(header.as_str(), "\r\n" | "\n") {
        header.clear();
        if !matches!(request.read_line(&mut header), Ok(n) if n > 0) {
            break;
        }
    }
    if !matches!(header.as_str(), "\r\n" | "\n") {
        return Ok(());
    }
    let parts: Vec<_> = line.split_ascii_whitespace().collect();
    if parts.len() != 3
        || !matches!(parts[0], "GET" | "HEAD")
        || !parts[1]
            .strip_prefix('/')
            .is_some_and(|p| allowed.contains(p))
    {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return Ok(());
    }
    let mut f = fs::File::open(dist.join(&parts[1][1..]))?;
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        f.metadata()?.len()
    )?;
    if parts[0] == "GET" {
        io::copy(&mut f, &mut stream)?;
    }
    Ok(())
}

// Serve only the twelve known release files on loopback during cargo-binstall verification.
fn binstall_test(dist: &Path, manifest: &Path) -> Result<()> {
    let rustc = String::from_utf8(capture(Command::new("rustc").arg("-vV"))?)?;
    let native = rustc
        .lines()
        .find_map(|s| s.strip_prefix("host: "))
        .filter(|target| TARGETS.contains(target))
        .ok_or("unsupported binstall validation host")?;
    let temp = tempfile::tempdir()?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    // A per-binary URL lets binstall apply --bin before resolving downloads.
    // The development manifest also declares the private Travel helper; it is
    // not a second public CLI asset and must not alias the selected raw binary.
    let url = format!(
        "http://{}/{{ bin }}-{{ target }}{{ binary-ext }}",
        listener.local_addr()?
    );
    let stop = Arc::new(AtomicBool::new(false));
    let finished = stop.clone();
    let dist = dist.to_owned();
    let server = std::thread::spawn(move || -> io::Result<()> {
        let allowed: BTreeSet<_> = asset_names()
            .into_iter()
            .flat_map(|n| [format!("{n}.sig"), n])
            .collect();
        let allowed = Arc::new(allowed);
        let mut workers = Vec::new();
        while !finished.load(Ordering::Acquire) {
            let (stream, _) = match listener.accept() {
                Ok(v) => v,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                }
                Err(e) => return Err(e),
            };
            workers.retain(|handle: &std::thread::JoinHandle<()>| !handle.is_finished());
            if workers.len() >= 16 {
                continue;
            }
            let allowed = allowed.clone();
            let dist = dist.clone();
            workers.push(std::thread::spawn(move || {
                if let Err(error) = serve_asset(stream, &dist, &allowed)
                    && !matches!(
                        error.kind(),
                        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                    )
                {
                    eprintln!("Release fixture connection failed: {error}");
                }
            }));
        }
        for handle in workers {
            let _ = handle.join();
        }
        Ok(())
    });
    let result = (|| -> Result<()> {
        for target in TARGETS {
            let install = temp.path().join(target);
            fs::create_dir(&install)?;
            run(Command::new("cargo-binstall")
                .args([
                    "--no-confirm",
                    "--no-track",
                    "--disable-telemetry",
                    "--only-signed",
                    "--bin",
                    "fastgentic",
                    "--targets",
                    target,
                    "--allow-insecure-http",
                    "--strategies",
                    "crate-meta-data",
                    "--manifest-path",
                ])
                .arg(manifest)
                .arg("--install-path")
                .arg(install)
                .args(["--pkg-url", &url, "fastgentic"]))?;
        }
        Ok(())
    })();
    stop.store(true, Ordering::Release);
    server
        .join()
        .map_err(|_| "local verification server failed")??;
    result?;
    run(Command::new(
        temp.path()
            .join(native)
            .join(format!("fastgentic{}", std::env::consts::EXE_SUFFIX)),
    )
    .arg("doctor"))
}
// Verify the actual .crate bytes; Cargo generates the normalized manifests and lock.
fn inspect_source_crate(path: &Path, version: &str) -> Result<()> {
    let prefix = format!("fastgentic-{version}/");
    let mut expected: BTreeSet<_> = [
        "Cargo.toml",
        "Cargo.toml.orig",
        "Cargo.lock",
        "LICENSE",
        "README.md",
        "build.rs",
        "src/main.rs",
        "src/cache.rs",
        "src/assets.json",
    ]
    .into_iter()
    .collect();
    let file = flate2::read::GzDecoder::new(fs::File::open(path)?);
    for entry in tar::Archive::new(file).entries()? {
        let entry = entry?;
        let path = entry.path()?;
        let name = path
            .to_str()
            .and_then(|s| s.strip_prefix(&prefix))
            .ok_or("invalid source package path")?;
        if !entry.header().entry_type().is_file() || !expected.remove(name) {
            return Err(format!("unexpected source crate member {name}").into());
        }
    }
    if !expected.is_empty() {
        return Err(format!("missing source crate members {expected:?}").into());
    }
    Ok(())
}

pub(super) fn publish(version: &str, prepare_only: bool, preview: bool) -> Result<()> {
    let dist = Path::new("dist/main");
    // Always start from an empty crate tree; stale generated files must never be uploaded.
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("crate");
    let source = std::env::var("FASTGENTIC_VERIFY_PUBLISHED_SOURCE").ok();
    let readme = verification_readme(source.as_deref(), prepare_only)?;
    prepare(version, dist, &dir, readme.as_deref())?;
    let manifest = dir.join("Cargo.toml");
    run(Command::new("cargo")
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .args(["package", "--manifest-path"])
        .arg(&manifest))?;
    let source_crate = dir.join(format!("target/package/fastgentic-{version}.crate"));
    inspect_source_crate(&source_crate, version)?;
    binstall_test(dist, &manifest)?;
    binstall_test(dist, Path::new("Cargo.toml"))?;
    // Exercise the standalone, tagged manifest exactly as documented for previews.
    let preview_dir = tempfile::tempdir()?;
    let preview_manifest = preview_dir.path().join("Cargo.toml");
    let standalone = fs::read_to_string("scripts/binstall/preview.toml")?;
    if !standalone
        .lines()
        .any(|line| line == format!("version = \"{version}\""))
    {
        return Err("the preview Binstall manifest must match the release version".into());
    }
    fs::write(&preview_manifest, standalone)?;
    binstall_test(dist, &preview_manifest)?;
    if prepare_only {
        if std::env::var("FASTGENTIC_VERIFY_PUBLISHED_REGISTRY").as_deref() == Ok("1")
            && !registry_contains(version, &source_crate)?
        {
            return Err("expected published crate is missing from crates.io".into());
        }
        return Ok(());
    }
    let head = std::env::var("GITHUB_SHA")?;
    let tag = format!("v{version}");
    let pages: Value = serde_json::from_slice(&capture(Command::new("gh").args([
        "api",
        "--paginate",
        "--slurp",
        &format!("repos/{REPO}/releases?per_page=100"),
    ]))?)?;
    let mut existing = None;
    for p in pages.as_array().ok_or("invalid release pages")? {
        for r in p.as_array().ok_or("invalid release list")? {
            if r["tag_name"] == tag {
                existing = Some(r);
                break;
            }
        }
    }
    if let Some(r) = existing {
        if r["target_commitish"] != head {
            return Err("release version belongs to another commit".into());
        }
    } else {
        let title = if preview {
            format!("Fastgentic {version} native preview")
        } else {
            format!("Fastgentic {version}")
        };
        let notes = if preview {
            "Six signed native installers passed platform acceptance. Demo packages qualify independently. Check each demo run before using its pinned README commands. CLI and deployment runtime paths use Rust. Stable promotion requires isolated PostgreSQL/image and production-packaging qualification. This preview does not publish a crates.io package or claim live cloud qualification."
        } else {
            "Signed binaries for macOS, Windows and Linux on x86-64 and ARM64."
        };
        run(Command::new("gh").args([
            "release", "create", &tag, "--repo", REPO, "--target", &head, "--draft", "--title",
            &title, "--notes", notes,
        ]))?;
    }
    let names = asset_names();
    if existing.is_none_or(|r| r["draft"] == true) {
        let mut cmd = Command::new("gh");
        cmd.args(["release", "upload", &tag, "--repo", REPO, "--clobber"]);
        for name in &names {
            cmd.arg(dist.join(name))
                .arg(dist.join(format!("{name}.sig")));
        }
        run(&mut cmd)?;
        let mut publication = Command::new("gh");
        publication.args(["release", "edit", &tag, "--repo", REPO, "--draft=false"]);
        if preview {
            publication.args(["--prerelease", "--latest=false"]);
        }
        run(&mut publication)?;
    }
    let actual = String::from_utf8(capture(Command::new("gh").args([
        "api",
        &format!("repos/{REPO}/commits/{tag}"),
        "--jq",
        ".sha",
    ]))?)?;
    if actual.trim() != head {
        return Err("public release tag differs from build commit".into());
    }
    for name in names {
        let url = format!("https://github.com/{REPO}/releases/download/{tag}/{name}");
        let source = dist.join(name);
        let public = temp.path().join("public-asset");
        fetch(&url, &public, source.metadata()?.len())?;
        if hash(&public)? != hash(&source)? {
            return Err("public asset checksum mismatch".into());
        }
        let signature = temp.path().join("public-signature");
        fetch(&format!("{url}.sig"), &signature, 16384)?;
        verify(&public, &signature)?;
    }
    if preview {
        return Ok(());
    }
    // This command is the stable publication path, gated by production qualification.
    // The stable tag is the last effect. If promotion is interrupted, verify
    // the immutable registry checksum before resuming the GitHub transition.
    if !registry_contains(version, &source_crate)? {
        run(Command::new("cargo")
            .args(["publish", "--manifest-path"])
            .arg(manifest))?;
    }
    // A prior preview of these exact verified bytes may now be promoted.
    if existing.is_some_and(|release| release["prerelease"] == true) {
        run(Command::new("gh").args([
            "release",
            "edit",
            &tag,
            "--repo",
            REPO,
            "--prerelease=false",
            "--latest",
        ]))?;
    }
    Ok(())
}

pub(super) fn dev_published(number: u64) -> Result<bool> {
    let version = format!("0.0.{number}");
    let file =
        Path::new("dist/dev/crate/target/package").join(format!("fastgentic-dev-{version}.crate"));
    if number == 0 || !file.is_file() {
        return Err("expected a verified development crate".into());
    }
    matches_registry("fastgentic-dev", &version, &file)
}

// Public metadata only: no token is sent. crates.io requires an identifiable
// client even when Cargo itself already has valid publishing credentials.
fn registry_contains(version: &str, source_crate: &Path) -> Result<bool> {
    matches_registry("fastgentic", version, source_crate)
}

fn matches_registry(package: &str, version: &str, source_crate: &Path) -> Result<bool> {
    let temp = tempfile::tempdir()?;
    let info = temp.path().join("registry.json");
    let status = String::from_utf8(capture(
        Command::new("curl")
            .args([
                "--disable",
                "--silent",
                "--show-error",
                "--proto",
                "=https",
                "--max-time",
                "30",
                "--max-filesize",
                "1048576",
                "--user-agent",
                "fastgentic-release (https://github.com/profitgrowinginnovator/fastgentic)",
                "--write-out",
                "%{http_code}",
                "-o",
            ])
            .arg(&info)
            .arg(format!(
                "https://crates.io/api/v1/crates/{package}/{version}"
            )),
    )?)?;
    match status.as_str() {
        "404" => Ok(false),
        "200" => {
            let metadata = read(info)?;
            if metadata["version"]["checksum"] != hash(source_crate)?
                || metadata["version"]["num"] != version
                || metadata["version"]["yanked"] != false
            {
                return Err("crates.io already holds different package bytes".into());
            }
            Ok(true)
        }
        _ => Err(format!("registry returned HTTP {status}").into()),
    }
}

#[cfg(test)]
mod verification_tests {
    use super::*;

    #[test]
    fn published_documentation_cannot_override_a_new_publication_or_select_a_mutable_ref() {
        assert!(verification_readme(None, false).unwrap().is_none());
        assert!(verification_readme(Some(&"a".repeat(40)), false).is_err());
        for source in [
            "HEAD",
            "main",
            "v0.3.0",
            "--output=file",
            "../source",
            &"A".repeat(40),
        ] {
            assert!(verification_readme(Some(source), true).is_err());
        }
    }
}

/// Only the trusted publisher calls this. Treat the downloaded binary as opaque data.
pub(super) fn development(target: &str, number: u64, commit: &str, directory: &Path) -> Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if !matches!(target, "aarch64-apple-darwin" | "x86_64-unknown-linux-gnu")
        || number == 0
        || !build_provenance::commit(commit)
    {
        return Err("invalid development build identity".into());
    }
    let public = std::env::var("DEV_PUBLIC_KEY")?;
    let packet = STANDARD.decode(&public)?;
    let stable = fs::read_to_string("scripts/binstall/release.pub")?;
    if packet.len() != 42
        || !packet.starts_with(b"Ed")
        || packet[10..]
            == STANDARD.decode(stable.lines().last().ok_or("missing stable key")?)?[10..]
    {
        return Err("require a dedicated development signing key".into());
    }
    let version = format!("0.0.{number}");
    let name = format!("fastgentic-dev-{target}");
    let path = directory.join(&name);
    let meta = path.symlink_metadata()?;
    if !meta.is_file()
        || meta.len() == 0
        || meta.len() > 2 << 30
        || fs::read_dir(directory)?.count() != 1
    {
        return Err("expected exactly one native development binary".into());
    }
    let temp = tempfile::tempdir()?;
    let key = temp.path().join("development.pub");
    fs::write(
        &key,
        format!("untrusted comment: Fastgentic development\n{public}\n"),
    )?;
    signing::sign_verify_mode(
        &path,
        &directory.join(format!("{name}.sig")),
        &signing::environment_key()?,
        &key,
        false,
    )?;
    let url = format!("https://github.com/{REPO}/releases/download/dev-v{version}/{name}");
    let assets = BTreeMap::from([(
        target,
        json!({"url":url,"sha256":hash(&path)?,"size":meta.len()}),
    )]);
    let readme = format!(
        "# Fastgentic development build {version}\n\nExperimental build for `{target}` from commit `{commit}`. Use only with disposable data. Full release qualification is pending.\n\nInstall with `cargo binstall --only-signed fastgentic-dev@{version}`.\n"
    );
    let output = directory.join("crate");
    fs::create_dir(&output)?;
    render_crate(
        &version,
        &output,
        &public,
        &assets,
        Some(readme.as_bytes()),
        true,
    )
}

#[cfg(test)]
mod dev_tests {
    use super::*;
    #[test]
    fn dev_metadata_is_separate_from_stable() -> Result<()> {
        for (dev, package, tag) in [
            (true, "fastgentic-dev", "dev-v"),
            (false, "fastgentic", "v"),
        ] {
            let dir = tempfile::tempdir()?;
            render_crate(
                "0.0.42",
                dir.path(),
                "fixture",
                &BTreeMap::new(),
                Some(b"test"),
                dev,
            )?;
            let manifest = fs::read_to_string(dir.path().join("Cargo.toml"))?;
            assert!(manifest.contains(&format!("name = \"{package}\"")));
            assert!(manifest.contains(&format!("/download/{tag}{{ version }}/")));
            assert!(!manifest.contains("@VERSION@"));
        }
        Ok(())
    }
}
