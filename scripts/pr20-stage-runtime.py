"""Stage an explicitly pinned source runtime without editing any installed release."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", nargs="?", type=Path)
args = parser.parse_args()
out = args.output.resolve() if args.output else root / "target/pr-20/source-install"
manifest_path = out / "runtime.json" if args.output else root / "target/pr-20/source-runtime.json"
if out.exists() or manifest_path.exists():
    parser.error("Choose a new staging directory and manifest; existing pins are never overwritten")

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

historical = json.loads((root / "scripts/binstall/v0.1.0.json").read_text())["platforms"]["macos-arm64"]
pins = {name: historical[name] for name in ["fastgentic-host", "fastgentic-compiler"]}
cache = Path.home() / ".cache/fastgentic"
base = next((p / "libexec/fastgentic" for p in cache.iterdir()
             if all((p / "libexec/fastgentic" / name).is_file()
                    and digest(p / "libexec/fastgentic" / name) == value
                    for name, value in pins.items())), None)
if base is None:
    parser.error("No checksum-qualified historical runtime inputs are installed")
for name in ["fastgentic", *pins]:
    if not (root / "target/release" / name).is_file():
        parser.error("Build the source CLI, host and compiler in release mode first")
lib = out / "libexec/fastgentic"
shutil.copytree(base, lib)
(out / "bin").mkdir()
for name in pins:
    shutil.copy2(root / "target/release" / name, lib / name)
shutil.copy2(root / "target/release/fastgentic", out / "bin/fastgentic")
manifest = {"schema_version": 1, "kind": "local-source-qualification", "platform": "macos-arm64",
            "binaries": {name: digest(lib / name) for name in pins}, "cargo_lock": digest(root / "Cargo.lock")}
manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
print(json.dumps({"output": str(out), "manifest": str(manifest_path), **manifest}))
