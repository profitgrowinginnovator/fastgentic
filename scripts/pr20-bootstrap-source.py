"""Build a local source qualification bundle without requiring an installed historical release."""
import argparse
import hashlib
import json
import os
import platform
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", type=Path)
parser.add_argument("--offline", action="store_true", help="Require already cached locked Cargo dependencies")
args = parser.parse_args()
if sys.platform != "darwin" or platform.machine() not in {"arm64", "aarch64"}:
    parser.error("This source bootstrap is qualified only for Apple Silicon macOS")
out = args.output.resolve()
if out.exists():
    parser.error("Choose a new source-bundle directory; existing state is never replaced")

def run(command, env=None, timeout=1800):
    print(json.dumps({"command": [str(part) for part in command]}), flush=True)
    result = subprocess.run(command, cwd=root, env=env, timeout=timeout)
    print(json.dumps({"exit": result.returncode}), flush=True)
    result.check_returncode()

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

if not args.offline:
    run(["cargo", "+1.97.0-aarch64-apple-darwin", "fetch", "--locked"])
run(["cargo", "+1.97.0-aarch64-apple-darwin", "build", "--release", "-p", "fastgentic", "-p", "fastgentic-host", "-p", "fastgentic-compiler", "--locked", "--offline", "--jobs", "4"])
run([sys.executable, "scripts/cargo-v4.py", "build", "-p", "fastgentic-local-infrastructure", "--target", "wasm32-wasip3", "--locked", "--offline"])
run([sys.executable, "scripts/build-infrastructure.py", "--compiler", str(root / "target/release/fastgentic-compiler")])
with tempfile.TemporaryDirectory(prefix="fastgentic-source-pins-") as temporary:
    pins = Path(temporary) / "pins.json"
    pins.write_text(json.dumps({name: digest(root / "target/release" / name) for name in ["fastgentic-host", "fastgentic-compiler"]}))
    env = {**os.environ, "FASTGENTIC_FROZEN_BINARIES": str(root / "target/release"), "FASTGENTIC_QUALIFICATION_PINS": str(pins)}
    run([sys.executable, "scripts/build-invoice.py"], env=env)
run([sys.executable, "scripts/pr13/release.py", str(out), "--native-dir", str(root / "target/release"), "--version", "0.1.0-local-source"])
manifest = {"schema_version": 1, "kind": "local-source-qualification", "platform": "macos-arm64",
            "binaries": {name: digest(out / "libexec/fastgentic" / name) for name in ["fastgentic-host", "fastgentic-compiler"]},
            "cargo_lock": digest(root / "Cargo.lock")}
(out / "runtime.json").write_text(json.dumps(manifest, indent=2) + "\n")
print(json.dumps({"result": "passed", "output": str(out), "manifest": str(out / "runtime.json"), "historical_release_required": False}), flush=True)
