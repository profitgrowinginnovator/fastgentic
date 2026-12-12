"""Build the human extension with the retained compiler and compose its local profile."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import argparse

parser = argparse.ArgumentParser()
parser.add_argument("--audited", action="store_true")
audited = parser.parse_args().audited

root = Path(__file__).resolve().parents[2]
out = root / "target/pr-09"
registry = out / "human-registry"
registry.mkdir(exist_ok=True, parents=True)
compiler = root / "target/pr-06a-production/fastgentic-compiler"
guest = out / ("audited-guests" if audited else "guests")
guest.mkdir(exist_ok=True)
tools = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
wt = tools / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def run(*args):
    subprocess.run(args, cwd=root, timeout=300, check=True)


assert (
    sha(compiler) == "8de9435ef067db096658ec8c485e9e968458020f573f7631ba1fbdf7cd628d93"
)
run(
    sys.executable,
    "scripts/cargo-v4.py",
    "build",
    "-Z",
    "unstable-options",
    "--artifact-dir",
    guest,
    "-p",
    "fastgentic-human",
    "-p",
    "fastgentic-local-infrastructure",
    "-p",
    "fastgentic-sqlite-provider",
    "--features",
    "fastgentic-local-infrastructure/invoice-ai,fastgentic-local-infrastructure/workforce,fastgentic-sqlite-provider/"
    + ("audited-workforce" if audited else "workforce"),
    "--target",
    "wasm32-wasip3",
    "--locked",
    "--offline",
)
manifest = json.loads((root / "examples/house-buying/human.json").read_bytes())
runtime = registry / "human.wasm"
run(wt, "strip", guest / "fastgentic-human.wasm", "-o", runtime)
manifest["runtime"] = {
    "path": runtime.name,
    "sha256": sha(runtime),
    "world": "fastgentic:runtime/application@0.1.0",
}
(registry / "human.extension.json").write_text(json.dumps(manifest, indent=2))
app = out / "application"
if not audited or not (app / "application.wasm").exists():
    run(
        compiler,
        "build",
        root / "examples/house-buying/application.json",
        registry,
        app,
    )
profile = out / ("audited-profile" if audited else "human-profile")
profile.mkdir(exist_ok=True)
definition = json.loads((root / "examples/infrastructure/local-ai.json").read_text())
definition["providers"]["workforce"] = "audited-sqlite@1" if audited else "sqlite@1"
(profile / "definition.json").write_text(json.dumps(definition, indent=2))
run(
    compiler,
    "embed-definition",
    profile / "definition.json",
    profile / "definition.wat",
)
run(wt, "parse", profile / "definition.wat", "-o", profile / "definition.wasm")
deps = {
    "local": guest / "local-infrastructure.wasm",
    "sqlite": guest / "sqlite-provider.wasm",
    "data": profile / "definition.wasm",
}
args = [
    tools / "wac/bin/wac",
    "compose",
    "examples/infrastructure/local.wac",
    "-o",
    profile / "infrastructure.wasm",
]
for name, path in deps.items():
    args += ["--dep", f"fastgentic:{name}={path}"]
run(*args)
run(wt, "validate", "--features", "all", profile / "infrastructure.wasm")
pins = {name: sha(p) for name, p in deps.items()}
pins.update(
    composed=sha(profile / "infrastructure.wasm"),
    application=sha(app / "application.wasm"),
    compiler=sha(compiler),
)
(profile / "lock.json").write_text(json.dumps(pins, indent=2) + "\n")
print(json.dumps(pins))
