"""Prepare the Cargo package and publish the exact signed assets for a main commit."""
from functools import partial
import hashlib
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
from threading import Thread
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
DIST = ROOT / "dist/main"
REPO = "profitgrowinginnovator/fastgentic"
TARGETS = [arch + "-" + os_target for os_target in
           ("apple-darwin", "pc-windows-msvc", "unknown-linux-gnu") for arch in ("x86_64", "aarch64")]


def gh(*args):
    return subprocess.check_output(["gh", *args], text=True).strip()


def checksum(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def run(*args):
    subprocess.run(args, check=True)


def prepare(version):
    if not re.fullmatch(r"0\.2\.(?:0|[1-9][0-9]*)", version):
        raise ValueError("invalid release version")
    key = (ROOT / "scripts/binstall/release.pub").read_text().splitlines()[-1]
    crate = ROOT / "dist/crate"
    src = crate / "src"
    src.mkdir(parents=True, exist_ok=True)
    meta = {}
    url = f"https://github.com/{REPO}/releases/download/v{version}/"
    for target in TARGETS:
        name = "fastgentic-" + target + (".exe" if "windows" in target else "")
        asset = DIST / name
        run("minisign", "-V", "-P", key, "-m", asset, "-x", str(asset) + ".sig")
        meta[target] = {"url": url + name, "sha256": checksum(asset), "size": asset.stat().st_size}
    (src / "assets.json").write_text(json.dumps(meta, indent=2))
    shutil.copyfile(ROOT / "scripts/distribution/source.rs", src / "main.rs")
    shutil.copyfile(ROOT / "crates/release-installer/src/cache.rs", src / "cache.rs")
    (crate / "build.rs").write_text('fn main() { println!("cargo:rustc-env=FASTGENTIC_TARGET={}", std::env::var("TARGET").unwrap()); }\n')
    for filename in ("LICENSE", "README.md"):
        shutil.copyfile(ROOT / filename, crate / filename)
    (crate / "Cargo.toml").write_text(f"""[package]
name = "fastgentic"
version = "{version}"
edition = "2024"
license = "MIT"
description = "Fastgentic signed WASI application runtime"
repository = "https://github.com/{REPO}"
[dependencies]
sha2 = "0.11"
hex = "0.4"
tempfile = "3"
serde_json = "1"
[target.'cfg(unix)'.dependencies]
rustix = {{ version = "1", features = ["process"] }}
[package.metadata.binstall]
pkg-url = "{{ repo }}/releases/download/v{{ version }}/{{ name }}-{{ target }}{{ binary-ext }}"
pkg-fmt = "bin"
disabled-strategies = ["quick-install", "compile"]
[package.metadata.binstall.signing]
algorithm = "minisign"
pubkey = "{key}"
file = "{{ url }}.sig"
[workspace]
""")
    return crate, meta


def publish(version):
    crate, meta = prepare(version)
    manifest = crate / "Cargo.toml"
    run("cargo", "package", "--manifest-path", manifest)
    with tempfile.TemporaryDirectory() as temp:
        handler = partial(SimpleHTTPRequestHandler, directory=str(DIST))
        with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            Thread(target=server.serve_forever, daemon=True).start()
            try:
                run("cargo-binstall", "--no-confirm", "--no-track", "--disable-telemetry",
                    "--only-signed", "--allow-insecure-http", "--strategies", "crate-meta-data",
                    "--manifest-path", manifest, "--install-path", temp, "--pkg-url",
                    f"http://127.0.0.1:{server.server_port}/{{ name }}-{{ target }}{{ binary-ext }}", "fastgentic")
            finally:
                server.shutdown()
        run(Path(temp) / "fastgentic", "doctor")
    tag = "v" + version
    head = os.environ["GITHUB_SHA"]
    # A published release is immutable. A retry can finish an interrupted draft.
    releases = json.loads(gh("api", "--paginate", "--slurp", f"repos/{REPO}/releases?per_page=100"))
    existing = next((r for page in releases for r in page if r["tag_name"] == tag), None)
    if existing and existing["target_commitish"] != head:
        raise ValueError("release version already belongs to another commit")
    if not existing:
        gh("release", "create", tag, "--repo", REPO, "--target", head, "--draft",
           "--title", f"Fastgentic {version}", "--notes", "Signed binaries for macOS, Windows and Linux on x86-64 and ARM64.")
    names = [s["url"].split("/")[-1] for s in meta.values()]
    if version == "0.2.0":
        names.extend("fastgentic-engines-" + target + ".zip" for target in TARGETS
                     if target not in ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu"))
    if existing is None or existing["draft"]:
        gh("release", "upload", tag, "--repo", REPO, "--clobber",
           *(str(DIST / (name + ext)) for name in names for ext in ("", ".sig")))
        gh("release", "edit", tag, "--repo", REPO, "--draft=false")
    if gh("api", f"repos/{REPO}/commits/{tag}", "--jq", ".sha") != head:
        raise ValueError("public tag does not identify this build")
    for name in names:
        # Minisign includes the signing time. A retry may legitimately produce
        # a different signature for the identical executable.
        for ext in ("", ".sig"):
            path = DIST / (name + ext)
            with urllib.request.urlopen(f"https://github.com/{REPO}/releases/download/{tag}/{path.name}", timeout=180) as f:
                if ext == ".sig":
                    with tempfile.TemporaryDirectory() as temp:
                        sig = Path(temp) / "asset.sig"
                        sig.write_bytes(f.read(16384))
                        run("minisign", "-V", "-p", ROOT / "scripts/binstall/release.pub",
                            "-m", DIST / name, "-x", sig)
                elif hashlib.file_digest(f, "sha256").hexdigest() != checksum(path):
                    raise ValueError("public release bytes differ: " + path.name)
    registry = f"https://crates.io/api/v1/crates/fastgentic/{version}"
    try:
        with urllib.request.urlopen(registry, timeout=30) as response:
            published = json.load(response)["version"]["checksum"]
    except urllib.error.HTTPError as exc:
        if exc.code != 404:
            raise
        run("cargo", "publish", "--manifest-path", manifest)
    else:
        if checksum(crate / f"target/package/fastgentic-{version}.crate") != published:
            raise ValueError("crates.io already contains a different package")


if __name__ == "__main__":
    publish(sys.argv[1])
