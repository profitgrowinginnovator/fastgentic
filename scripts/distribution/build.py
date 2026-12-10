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
# The CLI lock and optional source-example guests advanced in PRs 20–22.
# The packaged default registry and infrastructure still come from SEEDS below.
EXAMPLE_SOURCE = "2f2627b16eb200b9db6e777a8480a50bd7ba73990e7a4a536077e6c7973eff39"
MAC = "aarch64-apple-darwin"
LINUX = "x86_64-unknown-linux-gnu"
SEEDS = {
    MAC: "9a42a13672c80f1918fa4344541295bec6cdf5d760d9268ed586ca248380683d",
    LINUX: "7c71164c15adf3b1cb1a82f0931df796ebfabe776e163dab144585a82b99790b",
}


def run(*args, **kwargs):
    subprocess.run(args, check=True, **kwargs)


def checksum(path):
    with path.open("rb") as src:
        return hashlib.file_digest(src, "sha256").hexdigest()


def frozen_engines(triple, version, temp, native, receipt, run_id):
    suffix = ".exe" if os.name == "nt" else ""
    names = {f"fastgentic-{kind}{suffix}": receipt[kind] for kind in ("host", "compiler")}
    bundle = "fastgentic-engines-" + triple + ".zip"
    if version == "0.2.0":
        # Bootstrap the durable release from the exact native acceptance job.
        run("gh", "run", "download", str(run_id), "--repo", "profitgrowinginnovator/fastgentic",
            "--name", "binary-" + triple, "--dir", temp / "qualified")
        asset = temp / "qualified" / ("fastgentic-" + triple + suffix)
        if checksum(asset) != receipt["asset_sha256"]:
            sys.exit("Qualified installer digest mismatch.")
        asset.chmod(0o700)
        cache = temp / "qualified-cache"
        cache.mkdir(mode=0o700)
        env = {**os.environ, "LOCALAPPDATA": str(cache), "XDG_CACHE_HOME": str(cache)}
        run(asset, "doctor", env=env, timeout=300)
        for name, digest in names.items():
            matches = [path for path in cache.rglob(name) if path.is_file() and checksum(path) == digest]
            if len(matches) != 1:
                sys.exit("Expected one qualified engine matching " + name)
            shutil.copy2(matches[0], native / name)
        dest = ROOT / "dist/main"
        dest.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(dest / bundle, "w", compression=zipfile.ZIP_DEFLATED) as z:
            for name in sorted(names):
                entry = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
                z.writestr(entry, (native / name).read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
    else:
        url = "https://github.com/profitgrowinginnovator/fastgentic/releases/download/v0.2.0/" + bundle
        archive = temp / bundle
        with urllib.request.urlopen(url, timeout=180) as response, archive.open("xb") as dst:
            shutil.copyfileobj(response, dst)
        with zipfile.ZipFile(archive) as z:
            if sorted(z.namelist()) != sorted(names):
                sys.exit("Unexpected frozen engine archive contents.")
            for name, digest in names.items():
                if z.getinfo(name).file_size > 200_000_000:
                    sys.exit("Engine exceeds the release size bound.")
                data = z.read(name)
                if hashlib.sha256(data).hexdigest() != digest:
                    sys.exit("Frozen engine digest mismatch: " + name)
                (native / name).write_bytes(data)
                (native / name).chmod(0o755)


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
    run("git", "diff", "--exit-code", EXAMPLE_SOURCE, "HEAD", "--", "Cargo.lock", "components")
    run("git", "diff", "--exit-code", BASE, "HEAD", "--", "wit", "crates/kernel", "crates/compiler", "crates/host",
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
    evidence = json.loads((ROOT / "scripts/binstall/v0.2.0-engines.json").read_bytes())
    receipt = next(r for r in evidence["platforms"] if r["target"] == triple)
    if triple not in SEEDS:
        frozen_engines(triple, version, temp, native, receipt, evidence["workflow_run"])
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
    for kind in ("compiler", "host"):
        if binaries["fastgentic-" + kind] != receipt[kind]:
            sys.exit("Qualified native binary digest mismatch: " + kind)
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
