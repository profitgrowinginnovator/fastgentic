"""Assemble the public release from locked native builds and P3 fixtures."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import tarfile
import subprocess

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser()
parser.add_argument("output", type=Path)
parser.add_argument(
    "--platform", default="macos-arm64"
)
parser.add_argument("--linux-tools", type=Path)
parser.add_argument("--cloud-tools", type=Path)
parser.add_argument("--release-pins", type=Path, help="Platform-specific CLI, host and compiler hashes for this Cargo.lock")
parser.add_argument("--native-dir", type=Path, help="Directory containing the three release executables")
parser.add_argument("--tool-notices", type=Path)
parser.add_argument("--triple", help="Rust target triple for a platform distribution")
parser.add_argument("--version", default="0.1.0")
parser.add_argument(
    "--signing-key",
    type=Path,
    help="Ed25519 release key for detached checksum signature",
)
args = parser.parse_args()
dest = args.output.resolve()
dest.mkdir(parents=True, exist_ok=False)
lib = dest / "libexec/fastgentic"


def copy(src, dst):
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


native = (
    ROOT / "target/pr-11/runtime"
    if args.platform == "macos-arm64"
    else ROOT / "target/x86_64-unknown-linux-gnu/release"
)
pins = json.loads((ROOT / "docs/evidence/pr-11/runtime.json").read_bytes())["binaries"]
suffix = ".exe" if args.triple and "windows" in args.triple else ""
if args.native_dir:
    native = args.native_dir
for n in pins:
    if not args.native_dir and args.platform == "macos-arm64" and digest(native / n) != pins[n]:
        raise ValueError("frozen binary mismatch: " + n)
    copy(native / (n + suffix), lib / (n + suffix))
copy(
    (args.native_dir or (ROOT / "target/release" if args.platform == "macos-arm64" else native))
    / ("fastgentic" + suffix),
    dest / ("bin/fastgentic" + suffix),
)
tools = Path(os.getenv("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
for n, tool_path in (
    ("wac", "wac/bin/wac"),
    ("wasm-tools", "wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
):
    # The frozen compiler locates both tools relative to P3_DEV_ROOT.
    copy(
        args.linux_tools / (n + suffix) if args.linux_tools else tools / tool_path,
        lib / "tools" / (tool_path + suffix),
    )
for name in ("local.wac", "local.json", "resource-policy.json"):
    copy(ROOT / "examples/infrastructure" / name, lib / name)
for name, src in (("local", "local-infrastructure"), ("sqlite", "sqlite-provider")):
    copy(ROOT / f"target/wasm32-wasip3/debug/{src}.wasm", lib / (name + ".wasm"))
shutil.copytree(ROOT / "target/pr-06/registry", lib / "registry")
copy(ROOT / "deployment/profiles.json", lib / "profiles.json")
if args.cloud_tools:
    pins = {}
    for name in ("fastgentic-host", "fastgentic-ingress"):
        src = args.cloud_tools / name
        with src.open("rb") as f:
            hdr = f.read(20)
        if hdr[:6] != b"\x7fELF\x02\x01" or hdr[18:20] != b"\x3e\x00":
            raise ValueError("expected Linux amd64 image executable")
        copy(src, lib / "cloud/linux-amd64" / name)
        pins[name] = digest(src)
    expected = json.loads((ROOT / "scripts/binstall/v0.1.0.json").read_bytes())
    if pins["fastgentic-host"] != expected["platforms"]["linux-amd64"]["fastgentic-host"]:
        raise ValueError("cloud host differs from qualified release")
    (lib / "cloud/linux-amd64/pins.json").write_text(json.dumps(pins))
for path, name in (
    (ROOT / "examples/embedded-react/app.jsx", "app.jsx"),
    (ROOT / "examples/embedded-react/index.html", "index.html"),
    (ROOT / "examples/embedded-react-native/NativeApp.jsx", "NativeApp.jsx"),
    (ROOT / "examples/embedded-react-native/StarterApp.jsx", "StarterApp.jsx"),
    (ROOT / "sdk/babel.config.js", "babel.config.js"),
):
    copy(path, lib / "sdk" / name)
for example in ("onboarding", "invoice"):
    statements = ROOT / "examples" / example / "statements"
    if statements.is_dir() and json.loads((statements.parent / "example.json").read_bytes()).get("statement_source") != "bindings-v1":
        shutil.copytree(statements, lib / "examples" / example / "statements")
    for name in ("application.json", "input.json", "example.json"):
        source = ROOT / "examples" / example / name
        if source.is_file():
            copy(source, lib / "examples" / example / name)
from record_template import package

for source in (ROOT / "examples/travel", ROOT / "examples/house-buying/buyerfunding"):
    package(source, lib / "examples" / source.name, lib / "registry")
copy(ROOT / "LICENSE", dest / "LICENSE")
from notices import collect

collect(
    ROOT,
    dest / "notices",
    args.triple or ("aarch64-apple-darwin" if args.platform == "macos-arm64" else "x86_64-unknown-linux-gnu"),
)
if args.tool_notices:
    for name in ("wac", "wasm-tools"):
        shutil.copytree(args.tool_notices / name, dest / "notices" / name)
else:
    for f in (tools / "wasm-tools-1.264.0-aarch64-macos").glob("LICENSE*"):
        copy(f, dest / "notices/wasm-tools" / f.name)
    wac_license = next(
        (Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/src").glob(
            "*/wac-cli-0.12.0/LICENSE"
        )
    )
    copy(wac_license, dest / "notices/wac/LICENSE")
metadata = {
    "platform": args.platform,
    "version": args.version,
    "cargo_lock": digest(ROOT / "Cargo.lock"),
    "files": {
        str(p.relative_to(dest)): digest(p)
        for p in sorted(dest.rglob("*"))
        if p.is_file()
    },
}
(dest / "inventory.json").write_text(json.dumps(metadata, indent=2) + "\n")
archive = dest.with_suffix(".tar.gz")
with tarfile.open(archive, "w:gz") as t:
    t.add(dest, arcname="." if args.triple else dest.name)
archive.with_suffix(".sha256").write_text(digest(archive) + "  " + archive.name + "\n")
if args.signing_key:
    subprocess.run(
        [
            "openssl",
            "pkeyutl",
            "-sign",
            "-rawin",
            "-inkey",
            args.signing_key,
            "-in",
            archive.with_suffix(".sha256"),
            "-out",
            archive.with_suffix(".sig"),
        ],
        check=True,
        timeout=15,
    )
print(archive, digest(archive))
