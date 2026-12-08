"""Build and qualify a native cargo-binstall asset on its target operating system."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[2]
BASE = "c03bbb157428a368af8dcd21028270d2e500e9a2e62d33bff4ffc841a8ad18bb"
MAC = "aarch64-apple-darwin"
LINUX = "x86_64-unknown-linux-gnu"
SEEDS = {
    MAC: "9a42a13672c80f1918fa4344541295bec6cdf5d760d9268ed586ca248380683d",
    LINUX: "7c71164c15adf3b1cb1a82f0931df796ebfabe776e163dab144585a82b99790b",
}


def run(*args, **kwargs):
    subprocess.run(args, check=True, **kwargs)


def main(triple, version):
    host = subprocess.check_output(["rustc", "-vV"], text=True)
    if f"host: {triple}" not in host.splitlines():
        sys.exit(f"Native qualification requires {triple}.")
    # These prequalified inputs can be reused only for the same source and lock.
    overlays = ("crates/kernel/src/filesystem.rs", "crates/kernel/src/filesystem/windows.rs")
    pins = json.loads((ROOT / "scripts/binstall/windows-engine.json").read_bytes())
    overlay = {name: subprocess.check_output(["git", "show", "HEAD:" + name]) for name in overlays}
    if {name: hashlib.sha256(data).hexdigest() for name, data in overlay.items()} != pins:
        sys.exit("Windows ownership source pin mismatch.")
    run("git", "diff", "--exit-code", "--quiet", BASE, "HEAD", "--", "Cargo.lock",
        "components", "wit", "crates/kernel", "crates/compiler", "crates/host",
        "crates/contracts", "scripts/build-invoice.py", *[":(exclude)" + name for name in overlays])
    target = ROOT / "target"
    native = target / "release"
    suffix = ".exe" if os.name == "nt" else ""
    seed = triple if triple in SEEDS else MAC
    asset = "fastgentic-" + seed
    temp = Path(tempfile.mkdtemp(dir=os.getenv("RUNNER_TEMP")))
    with urllib.request.urlopen("https://github.com/profitgrowinginnovator/fastgentic/releases/download/v0.1.0/" + asset, timeout=120) as src:
        path = temp / "seed"
        with path.open("wb") as out:
            shutil.copyfileobj(src, out)
    with path.open("rb") as src:
        if hashlib.file_digest(src, "sha256").hexdigest() != SEEDS[seed]:
            sys.exit("Qualified seed checksum mismatch.")
    with zipfile.ZipFile(path) as z, z.open("payload.tgz") as src, (temp / "seed.tgz").open("wb") as out:
        shutil.copyfileobj(src, out)
    with tarfile.open(temp / "seed.tgz") as tar:
        tar.extractall(temp, filter="data")
    base = next(temp.glob("fastgentic-*/libexec/fastgentic"))
    shutil.copytree(base / "registry", target / "pr-06/registry")
    guests = target / "wasm32-wasip3/debug"
    guests.mkdir(parents=True, exist_ok=True)
    for name, filename in (("local", "local-infrastructure"), ("sqlite", "sqlite-provider")):
        shutil.copy2(base / (name + ".wasm"), guests / (filename + ".wasm"))
    # Set the public CLI version in this disposable checkout only.
    for filename, before in (("Cargo.toml", 'name = "fastgentic"\nversion = "0.1.0"'),
                             ("Cargo.lock", 'name = "fastgentic"\nversion = "0.1.0"')):
        path = ROOT / filename
        content = path.read_text()
        if content.count(before) != 1:
            sys.exit("Review the release version series after changing the workspace version.")
        path.write_text(content.replace(before, before.replace("0.1.0", version)))
    run("cargo", "build", "--locked", "--release", "-p", "fastgentic")
    if triple not in SEEDS:
        frozen = temp / "engine-source"
        run("git", "-c", "core.autocrlf=false", "worktree", "add", "--detach", frozen, BASE)
        try:
            expected = json.loads((ROOT / "scripts/binstall/v0.1.0.json").read_bytes())["cargo_lock"]
            if hashlib.sha256((frozen / "Cargo.lock").read_bytes()).hexdigest() != expected:
                sys.exit("Frozen engine dependency lock mismatch.")
            if os.name == "nt":
                for name, data in overlay.items():
                    path = frozen / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(data)
            run("cargo", "build", "--locked", "--release", "-p", "fastgentic-host",
                "-p", "fastgentic-compiler", cwd=frozen, env={**os.environ, "CARGO_TARGET_DIR": str(frozen / "target")})
            for name in ("fastgentic-host", "fastgentic-compiler"):
                shutil.copy2(frozen / "target/release" / (name + suffix), native / (name + suffix))
        finally:
            run("git", "worktree", "remove", "--force", frozen)
    tools = temp / "tools/bin"
    tools.mkdir(parents=True)
    toolpaths = {"wac": "wac/bin/wac", "wasm-tools": "wasm-tools-1.264.0-aarch64-macos/wasm-tools"}
    if triple in SEEDS:
        for name in ("fastgentic-host", "fastgentic-compiler"):
            shutil.copy2(base / name, native / name)
        for name, source in toolpaths.items():
            shutil.copy2(base / "tools" / source, tools / name)
    else:
        for name, ver in (("wac-cli", "0.12.0"), ("wasm-tools", "1.264.0")):
            run("cargo", "install", "--locked", "--version", ver, "--root", tools.parent, name)
    lib_root = base.parent.parent
    os.environ["FASTGENTIC_BUILD_TOOLCHAIN"] = "+1.97.0"
    run("cargo", "fetch", "--locked")
    release = temp / "bundle"
    binaries = {name: hashlib.sha256((native / (name + suffix)).read_bytes()).hexdigest()
                for name in ("fastgentic", "fastgentic-host", "fastgentic-compiler")}
    if triple in SEEDS:
        released = json.loads((ROOT / "scripts/binstall/v0.1.0.json").read_bytes())
        platform = "macos-arm64" if triple == MAC else "linux-amd64"
        for name in ("fastgentic-host", "fastgentic-compiler"):
            if binaries[name] != released["platforms"][platform][name]:
                sys.exit("Frozen binary mismatch: " + name)
    pins = temp / "pins.json"
    pins.write_text(json.dumps({"cargo_lock": hashlib.sha256((ROOT / "Cargo.lock").read_bytes()).hexdigest(),
                                "platforms": {triple: binaries}}))
    run(sys.executable, "scripts/pr13/release.py", release, "--release-pins", pins, "--native-dir", native,
        "--platform", triple, "--triple", triple, "--version", version, "--linux-tools", tools,
        "--tool-notices", lib_root / "notices")
    payload = release.with_suffix(".tar.gz")
    with payload.open("rb") as src:
        digest = hashlib.file_digest(src, "sha256").hexdigest()
    dist = ROOT / "dist/main"
    dist.mkdir(parents=True, exist_ok=True)
    output = dist / ("fastgentic-" + triple + suffix)
    run("rustc", "--edition=2024", "-O", "scripts/distribution/bootstrap.rs", "-o", output,
        env={**os.environ, "RELEASE_ARCHIVE": str(payload), "RELEASE_SHA256": digest})
    run(output, "--version")
    run(output, "doctor")
    project = temp / "trip"
    run(output, "init", project, "--example", "travel")
    run(output, "build", "application.json", "-o", "application.wasm", cwd=project)
    run(output, "test", "application.json", cwd=project)
    print(json.dumps({p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                      for p in (release / "libexec/fastgentic").glob("fastgentic-*")}), flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
