#!/usr/bin/env python3
"""Build the offline PR-06 extension registry and compose the invoice application."""
from qualification_binaries import binary
import hashlib
import json
from pathlib import Path
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "target/pr-06"
REGISTRY = OUT / "registry"
ABI = "fastgentic:runtime/application@0.1.0"
TOOLS = Path(os.environ.get("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
WASM_TOOLS = TOOLS / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"


def cargo(*args):
    subprocess.run([sys.executable, "scripts/cargo-v4.py", "build", "--locked",
                    "--offline", *args], cwd=ROOT, check=True)


def artifact(name):
    filename = name + ".wasm"
    dest = REGISTRY / filename
    subprocess.run([WASM_TOOLS, "strip", ROOT / "target/wasm32-wasip3/debug" / filename,
                    "-o", dest], check=True)
    return dict(path=filename, sha256=hashlib.sha256(dest.read_bytes()).hexdigest(), world=ABI)


def write(filename, data):
    (REGISTRY / filename).write_text(json.dumps(data, indent=2) + "\n")


def main():
    REGISTRY.mkdir(parents=True, exist_ok=True)
    cargo("-p", "fastgentic-records", "-p", "fastgentic-router", "--target", "wasm32-wasip3")
    if not os.environ.get("FASTGENTIC_FROZEN_BINARIES"):
        cargo("-p", "fastgentic-compiler")
    compiler = binary(ROOT, "fastgentic-compiler")
    compiler_digest = hashlib.sha256(compiler.read_bytes()).hexdigest()
    write("router.json", artifact("capability-router"))
    validator = artifact("validate-records")
    for name, permissions in [("flow", ["invoke:validate", "invoke:save", "invoke:sql", "fs:sql",
                                        "sql:find_invoice", "sql:save_invoice"]),
                              ("sor", ["invoke:sql", "fs:sql", "sql:find_invoice", "sql:save_invoice"])]:
        kind = "fastgentic." + name + "@1"
        properties = dict(kind={"const": kind}, config={"type": "object"},
                          input_schema={"type": "object"}, output_schema={"type": "object"},
                          effects={"type": "string"}, permissions={"type": "array"})
        write(name + ".extension.json", dict(id=kind, definition_schema=dict(type="object",
              required=["kind", "config"], properties=properties, additionalProperties=False),
              input_schema={"type": "object"}, output_schema={"type": "object"},
              runtime=artifact(name + "-runtime"), lowering=validator, derived_contracts=True, requires=[], bindings={},
              effects="calls" if name == "flow" else "transaction", execution="deterministic",
              permissions=permissions, conformance=["invoice-intake"]))
    subprocess.run([compiler, "build",
                    ROOT / "examples/invoice/application.json", REGISTRY, OUT / "application",
                    *sys.argv[1:]],
                   check=True, timeout=600)
    assert hashlib.sha256(compiler.read_bytes()).hexdigest() == compiler_digest
    print("compiler SHA-256 before and after registration", compiler_digest)


if __name__ == "__main__":
    main()
