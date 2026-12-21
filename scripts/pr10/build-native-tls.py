"""Build an isolated P3-only entropy backend for the pinned rustls/ring qualification."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tomllib

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts"))
from isolated_cargo import CATALOG, workspace_dependencies

parser = argparse.ArgumentParser()
choice = parser.add_mutually_exclusive_group()
choice.add_argument("--postgres", action="store_true")
choice.add_argument("--vault", action="store_const", const="vault", dest="provider")
choice.add_argument(
    "--jetstream", action="store_const", const="jetstream", dest="provider"
)
choice.add_argument("--model", action="store_const", const="model", dest="provider")
choice.add_argument("--identity",action="store_const",const="identity",dest="provider")
args = parser.parse_args()
probe = root / "spikes/enterprise-egress"
provider = "postgres" if args.postgres else args.provider
source = root / "components/providers" / provider if provider else probe
out = root / "target/pr-10" / (provider or "native-tls")
out.mkdir(parents=True, exist_ok=True)
# This source patch applies to one audited upstream archive. Keep its checksum
# independent of updates to the application's dependency resolution.
entropy_checksum = "ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0"
cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
archive = next(cache.glob("*/getrandom-0.2.17.crate"))
if hashlib.sha256(archive.read_bytes()).hexdigest() != entropy_checksum:
    raise ValueError("unexpected getrandom source archive")
vendor = out / "getrandom-0.2.17"
with tarfile.open(archive) as tar:
    for member in tar.getmembers():
        if (
            not member.isfile()
            or Path(member.name).parts[0] != vendor.name
            or ".." in Path(member.name).parts
        ):
            raise ValueError("unexpected crate archive member")
    tar.extractall(out, filter="data")
p = vendor / "src/lib.rs"
before = '    } else if #[cfg(all(target_arch = "wasm32", target_os = "wasi"))] {'
assert p.read_text().count(before) == 1
p.write_text(
    p.read_text().replace(
        before,
        """    } else if #[cfg(all(target_arch = "wasm32", target_os = "wasi",target_env="p3"))] {
        mod imp {
            use core::mem::MaybeUninit;
            pub fn getrandom_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(),crate::Error> {
                for chunk in dest.chunks_mut(8) {
                    let random=wasip3::random::random::get_random_u64().to_ne_bytes();
                    for (slot, byte) in chunk.iter_mut().zip(random) { slot.write(byte); }
                }
                Ok(())
            }
        }
"""
        + before,
    )
)
with (vendor / "Cargo.toml").open("a") as f:
    f.write(
        f"""\n[target.'cfg(all(target_arch = "wasm32", target_os = "wasi", target_env = "p3"))'.dependencies.wasip3]
version = "{CATALOG["wasip3"]["version"]}"
default-features = false
"""
    )
(out / "src").mkdir(exist_ok=True)
shutil.copyfile(root / "components/fixtures/kernel/build.rs", out / "build.rs")
shutil.copytree(root / "wit/runtime", out / "wit", dirs_exist_ok=True)
for path in (source / "src").glob("*.rs"):
    (out / "src" / path.name).write_text(
        path.read_text()
        .replace("../../../wit/runtime", "wit")
        .replace("../../wit/runtime", "wit")
    )
if provider in ("model", "identity"):
    for name in (["https-json.rs", "model-assessment.rs"] if provider == "model" else ["https-json.rs"]):
        shutil.copyfile(root / "components/providers" / name, out / "src" / name)
    main = out / "src/main.rs"
    main.write_text(
        main.read_text()
        .replace("../../model-assessment.rs", "model-assessment.rs")
        .replace("../../https-json.rs", "https-json.rs")
    )
if args.postgres:
    shutil.copyfile(root / "components/providers/catalog.rs", out / "src/catalog.rs")
    main = out / "src/main.rs"
    main.write_text(main.read_text().replace("../../catalog.rs", "catalog.rs"))
    shutil.copyfile(
        root / "components/providers/execution-store.rs", out / "src/execution-store.rs"
    )
    store = out / "src/store.rs"
    store.write_text(
        store.read_text().replace("../../execution-store.rs", "execution-store.rs")
    )
manifest = source.joinpath("Cargo.toml").read_text()
manifest = manifest.replace("license.workspace = true", 'license = "MIT"')
manifest = manifest.replace("../../fixtures/kernel/build.rs", "build.rs").replace(
    "../../components/fixtures/kernel/build.rs", "build.rs"
)
# The patched getrandom source and the guest inherit the same root requirements.
names = tomllib.loads(manifest)["dependencies"]
manifest += '\n[workspace]\n' + workspace_dependencies(names)
(out / "Cargo.toml").write_text(
    manifest + '\n[patch.crates-io]\ngetrandom = {path="getrandom-0.2.17"}\n'
)
pins = (
    (root / "scripts/pr10" / f"{provider}.lock")
    if provider
    else (source / "Cargo.native-tls.lock")
)
shutil.copyfile(pins, out / "Cargo.lock")


def cargo(*args):
    subprocess.run(
        [
            sys.executable,
            root / "scripts/cargo-v4.py",
            *args,
            "--manifest-path",
            out / "Cargo.toml",
            "--offline",
        ],
        check=True,
        timeout=300,
    )


cargo(
    "build",
    "--release",
    *([] if provider else ["--features", "guest-tls"]),
    "--locked",
    "--target",
    "wasm32-wasip3",
    "--target-dir",
    Path(os.environ.get("FASTGENTIC_P3_TARGET_DIR",root / "target")),
    "-Z",
    "unstable-options",
    "--artifact-dir",
    out,
)
wasm = out / (
    f"fastgentic-{provider}-provider.wasm"
    if provider
    else "fastgentic-postgres-egress-probe.wasm"
)
dev = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
wt = dev / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"
subprocess.run([wt, "validate", "--features", "all", wasm], check=True, timeout=60)
wit = subprocess.check_output([wt, "component", "wit", wasm], text=True, timeout=60)
imports = [s.strip() for s in wit.splitlines() if s.strip().startswith("import wasi:")]
assert any("wasi:random/random@0.3." in s for s in imports), imports
assert all("@0.3." in s for s in imports), imports
(out / "imports.txt").write_text("\n".join(imports) + "\n")
print(
    "P3-only public imports",
    len(imports),
    "sha256",
    hashlib.sha256(wasm.read_bytes()).hexdigest(),
)
