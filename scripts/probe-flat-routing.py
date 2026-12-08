"""Compare four-way forwarding with the PR-06 binary tree using identical leaf components."""
from isolated_cargo import workspace_dependencies
import os
from pathlib import Path
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
base = root / "target/pr-07"
source = base / "flat-guest"
source.mkdir(parents=True, exist_ok=True)
shutil.copytree(root / "components/router/wit/deps", source / "wit/deps", dirs_exist_ok=True)
slots = ["first", "second", "third", "fourth"]
world = ["package fastgentic:flatprobe;", "world route {", "import fastgentic:definition/data@0.1.0;"]
for name in slots:
    world += ["import " + name + ": interface {", "use fastgentic:runtime/types@0.1.0.{context,step-result};",
              "step: async func(context:context,input:list<u8>,checkpoint:option<list<u8>>)->step-result;", "}"]
world += ["export fastgentic:runtime/application@0.1.0;", "}"]
(source / "wit/world.wit").write_text("\n".join(world))
shutil.copyfile(root / "components/router/build.rs", source / "build.rs")
shutil.copyfile(root / "spikes/routing/flat.rs", source / "main.rs")
(source / "Cargo.toml").write_text('''[workspace]
[package]
name = "routing-capacity"
version = "0.0.0"
edition = "2024"
[[bin]]
name = "routing-capacity"
path = "main.rs"
[dependencies]
wit-bindgen.workspace = true
serde_json.workspace = true
''' + workspace_dependencies(['wit-bindgen', 'serde_json']))
subprocess.run([sys.executable, root / "scripts/cargo-v4.py", "build", "--offline", "--target",
                "wasm32-wasip3", "--manifest-path", source / "Cargo.toml"], check=True, timeout=180,
               env=dict(os.environ, CARGO_TARGET_DIR=str(root / "target")))
dev = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
tree = base / "four-kinds"
# Reuse the PR-06 compiler's data and all four leaf instances exactly.
recipe = (tree / "compose.wac").read_text().split("let split0")[0]
abi = "fastgentic:runtime/application@0.1.0"
wires = ", ".join(f'{slot}: node{i}["{abi}"]' for i, slot in enumerate(slots))
recipe += f'let flat = new fastgentic:router {{ {wires}, "fastgentic:definition/data@0.1.0": definition["fastgentic:definition/data@0.1.0"], ... }};\nexport flat["{abi}"];\n'
flat = base / "flat"
flat.mkdir(exist_ok=True)
(flat / "compose.wac").write_text(recipe)
args = [dev / "wac/bin/wac", "compose", flat / "compose.wac", "-o", flat / "application.wasm",
        "--dep", f"fastgentic:data={tree / 'definition.wasm'}", "--dep",
        f"fastgentic:router={root / 'target/wasm32-wasip3/debug/routing-capacity.wasm'}"]
for i in range(4):
    args.extend(["--dep",f"fastgentic:runtime{i}={tree / f'runtime{i}.wasm'}"])
subprocess.run(args, check=True, timeout=60)
