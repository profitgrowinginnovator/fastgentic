"""Register two P3 extensions, compose the invoice and model profile using frozen native binaries."""
from pathlib import Path
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--frozen", type=Path, default=root / "target/pr-06a-production")
args = parser.parse_args()
base = args.frozen.resolve()
pin = json.loads((root / "docs/evidence/pr-06a/scaling.json").read_bytes())["frozen"]
compiler = base / "fastgentic-compiler"
out = root / "target/pr-07"
registry = out / "registry"
guest = root / "target/wasm32-wasip3/debug"
tools = (
    Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
    / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"
)


def run(cmd, **kw):
    subprocess.run(cmd, cwd=root, check=True, timeout=480, **kw)


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def check_freeze():
    for binary, digest in pin.items():
        assert sha(base / binary) == digest


check_freeze()
shutil.copytree(root / "target/pr-06/registry", registry, dirs_exist_ok=True)
run(
    [
        sys.executable,
        "scripts/cargo-v4.py",
        "build",
        "-p",
        "fastgentic-ai-capabilities",
        "--target",
        "wasm32-wasip3",
        "--locked",
        "--offline",
    ]
)
run([sys.executable, "scripts/build-infrastructure.py", "--ai", "--compiler", compiler])
source = root / "examples/invoice/application-ai.json"
for name in ("worker", "knowledge"):
    manifest = json.loads(
        (root / "examples/invoice/extensions" / (name + ".json")).read_bytes()
    )
    file = registry / (name + "-runtime.wasm")
    run([tools, "strip", guest / file.name, "-o", file])
    manifest["runtime"] = dict(
        path=file.name, sha256=sha(file), world="fastgentic:runtime/application@0.1.0"
    )
    (registry / (name + ".extension.json")).write_text(
        json.dumps(manifest, indent=2) + "\n"
    )
product = out / "invoice-ai"
run([compiler, "build", source, registry, product])
wit = subprocess.check_output(
    [tools, "component", "wit", product / "application.wasm"], text=True
)
assert "import wasi:sockets" not in wit and "import wasi:filesystem" not in wit
(product / "application.wit").write_text(wit)
check_freeze()
print(
    json.dumps(
        dict(
            frozen=pin,
            application=sha(product / "application.wasm"),
            infrastructure=sha(out / "profile/local-ai.wasm"),
        )
    )
)
