"""Provision the released host and build portable mobile fixtures from reviewed sources."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
import zipfile

root = Path(__file__).resolve().parents[3]
out = root / "target/pr-12"
mobile = root / "target/pr-14"
dev = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
portable = [
    "pr-12/application/application.wasm", "pr-12/application/definition.json",
    "pr-12/dispatch/application.wasm", "pr-12/dispatch/definition.json",
    "pr-14/embedded-infrastructure.wasm", "pr-14/onboarding/application.wasm",
    "pr-14/signed-catalogue/application.wasm", "pr-14/catalogue-sqlite.wasm",
]
platforms = {
    ("Darwin", "arm64"): ("macos-arm64", "aarch64-apple-darwin", "9a42a13672c80f1918fa4344541295bec6cdf5d760d9268ed586ca248380683d"),
    ("Linux", "x86_64"): ("linux-amd64", "x86_64-unknown-linux-gnu", "7c71164c15adf3b1cb1a82f0931df796ebfabe776e163dab144585a82b99790b"),
}


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def run(*args):
    subprocess.run(args, cwd=root, check=True, timeout=900)


def release():
    name, triple, checksum = platforms[platform.system(), platform.machine()]
    url = "https://github.com/profitgrowinginnovator/fastgentic/releases/download/v0.1.0/fastgentic-" + triple
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        with urllib.request.urlopen(url, timeout=120) as src, (tmp / "asset").open("xb") as f:
            shutil.copyfileobj(src, f)
        if digest(tmp / "asset") != checksum:
            raise ValueError("Release asset digest mismatch")
        with zipfile.ZipFile(tmp / "asset") as z, z.open("payload.tgz") as src, (tmp / "bundle").open("xb") as f:
            shutil.copyfileobj(src, f)
        with tarfile.open(tmp / "bundle") as tar:
            tar.extractall(tmp, filter="data")
        lib = tmp / ("fastgentic-" + name) / "libexec/fastgentic"
        dest = mobile / "runtime"
        dest.mkdir(parents=True, exist_ok=True)
        pins = json.loads((root / "scripts/binstall/v0.1.0.json").read_bytes())["platforms"][name]
        for n in ("fastgentic-host", "fastgentic-compiler"):
            if digest(lib / n) != pins[n]:
                raise ValueError("Qualified binary mismatch: " + n)
            shutil.copy2(lib / n, dest / n)
        if platform.system() == "Darwin":
            shutil.copytree(lib / "registry", root / "target/pr-07/registry", dirs_exist_ok=True)


def compile_components(path):
    os.environ.setdefault("P3_DEV_ROOT", str(dev))
    os.environ["FASTGENTIC_MOBILE_PLATFORM"] = "macos-arm64"
    sys.path.insert(0, str(root / "scripts/pr12"))
    from build import build, wt, guest, tools
    from profile_assets import native
    registry = root / "target/pr-07/registry"
    env = {**os.environ, "CARGO_TARGET_DIR": str(out / "guests")}
    def guest_build(*args):
        subprocess.run([sys.executable, root / "scripts/cargo-v4.py", "build", "--locked", "--offline",
                        "--target", "wasm32-wasip3", *args], env=env, cwd=root, timeout=900, check=True)
    guest_build("-p", "fastgentic-ai-capabilities", "--bin", "knowledge-runtime")
    wasm = registry / "knowledge-runtime.wasm"
    run(wt, "strip", guest / wasm.name, "-o", wasm)
    manifest = json.loads((root / "examples/invoice/extensions/knowledge.json").read_bytes())
    manifest["runtime"] = dict(path=wasm.name, sha256=digest(wasm), world="fastgentic:runtime/application@0.1.0")
    (registry / "knowledge.extension.json").write_text(json.dumps(manifest))
    guest_build("-p", "fastgentic-sqlite-provider", "--features", "audited-workforce,execution-history")
    build(sqlite=guest / "sqlite-provider.wasm")
    shutil.copy2(out / "infrastructure.wasm", mobile / "embedded-infrastructure.wasm")
    run(native / "fastgentic-compiler", "build", root / "examples/onboarding/application.json",
        registry, mobile / "onboarding")
    guest_build("-p", "fastgentic-records", "--bin", "flow-runtime", "--bin", "validate-records")
    run("cargo", "build", "--locked", "-p", "fastgentic-compiler")
    run("node", root / "scripts/pr14/hosted/signed-catalogue.mjs", "--build",
        mobile / "signed-catalogue", root / "target/debug/fastgentic-compiler", registry, guest)
    shutil.copy2(guest / "sqlite-provider.wasm", mobile / "catalogue-sqlite.wasm")
    # Apply the same component bound as package-infrastructure before either
    # device job starts. Avoid uploading a fixture the signer cannot admit.
    for name in portable:
        if name.endswith(".wasm") and (root / "target" / name).stat().st_size > 32 << 20:
            raise ValueError(f"{name} exceeds the 32 MiB component limit")
    with tarfile.open(path, "w:gz") as tar:
        for name in portable:
            tar.add(root / "target" / name, arcname=name, recursive=False)
            print(digest(root / "target" / name), name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["release", "build", "unpack"])
    parser.add_argument("archive", nargs="?", type=Path)
    args = parser.parse_args()
    if args.action == "release":
        release()
    elif args.action == "build":
        compile_components(args.archive)
    else:
        with tarfile.open(args.archive) as tar:
            if sorted(tar.getnames()) != sorted(portable) or not all(m.isfile() for m in tar):
                sys.exit("Unexpected fixture archive")
            tar.extractall(root / "target", filter="data")
        for name in portable:
            print(digest(root / "target" / name), name)
