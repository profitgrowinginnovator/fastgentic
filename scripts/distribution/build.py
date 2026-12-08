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
    # Qualified components retain their source, and native engines retain the release lock.
    # The operator CLI builds against the current workspace lock independently.
    run("git", "diff", "--exit-code", "--quiet", BASE, "HEAD", "--",
        "components", "wit", "crates/kernel", "crates/compiler", "crates/host",
        "crates/contracts", "scripts/build-invoice.py")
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
            released = json.loads((ROOT / "scripts/binstall/v0.1.0.json").read_bytes())
            if hashlib.sha256((frozen / "Cargo.lock").read_bytes()).hexdigest() != released["cargo_lock"]:
                sys.exit("Frozen engine dependency lock mismatch.")
            engine_target = temp / "engine-target"
            run("cargo", "build", "--locked", "--release", "-p", "fastgentic-host", "-p",
                "fastgentic-compiler", cwd=frozen, env={**os.environ, "CARGO_TARGET_DIR": str(engine_target)})
            for name in ("fastgentic-host", "fastgentic-compiler"):
                shutil.copy2(engine_target / "release" / (name + suffix), native / (name + suffix))
        finally:
            run("git", "worktree", "remove", str(frozen))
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
    cloud_tools = target / "cloud-tools"
    if triple == LINUX:
        shutil.copy2(base / "fastgentic-host", cloud_tools / "fastgentic-host")
    else:
        # Other target payloads contain the frozen Linux engine for offline deployment packaging.
        seed_url = "https://github.com/profitgrowinginnovator/fastgentic/releases/download/v0.1.0/fastgentic-" + LINUX
        seed_path = temp / "linux-seed"
        with urllib.request.urlopen(seed_url, timeout=180) as src, seed_path.open("wb") as dst:
            shutil.copyfileobj(src, dst)
        with seed_path.open("rb") as src:
            if hashlib.file_digest(src, "sha256").hexdigest() != SEEDS[LINUX]:
                sys.exit("Cloud host seed checksum mismatch.")
        with zipfile.ZipFile(seed_path) as archive, archive.open("payload.tgz") as payload:
            with tarfile.open(fileobj=payload, mode="r|gz") as inner:
                for entry in inner:
                    if entry.isfile() and entry.name.endswith("/libexec/fastgentic/fastgentic-host"):
                        with (cloud_tools / "fastgentic-host").open("xb") as out:
                            shutil.copyfileobj(inner.extractfile(entry), out)
                        break
    run(sys.executable, "scripts/pr13/release.py", release, "--release-pins", pins, "--native-dir", native,
        "--platform", triple, "--triple", triple, "--version", version, "--linux-tools", tools,
        "--tool-notices", lib_root / "notices", "--cloud-tools", cloud_tools)
    payload = release.with_suffix(".tar.gz")
    run(sys.executable, "scripts/distribution/inspect_payload.py", "archive", payload)
    with payload.open("rb") as src:
        digest = hashlib.file_digest(src, "sha256").hexdigest()
    dist = ROOT / "dist/main"
    dist.mkdir(parents=True, exist_ok=True)
    output = dist / ("fastgentic-" + triple + suffix)
    run("cargo", "build", "--release", "--locked", "-p", "fastgentic-release-installer",
        env={**os.environ, "RELEASE_ARCHIVE": str(payload), "RELEASE_SHA256": digest})
    shutil.copy2(target / "release" / ("fastgentic-release-installer" + suffix), output)
    run(sys.executable, "scripts/distribution/inspect_payload.py", "archive", payload, "--embedded-in", output)
    if triple == LINUX:
        run("bash", "scripts/distribution/clean-linux.sh", output, release)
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
