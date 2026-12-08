"""Compose the network application and local adapter profile with the PR-11 compiler."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from profile_assets import example, native, out, pins, root, sha, write

tools = Path(os.getenv("P3_DEV_ROOT", "/private/tmp/fastgentic-p3-qualification"))
wt = tools / "wasm-tools-1.264.0-aarch64-macos/wasm-tools"
guest = out / "guests/wasm32-wasip3/debug"


def run(*args):
    subprocess.run(
        args,
        cwd=root,
        env={**os.environ, "CARGO_TARGET_DIR": str(out / "guests")},
        timeout=600,
        check=True,
    )


def build(sqlite=None):
    for name, digest in pins.items():
        assert sha(native / name) == digest
    registry = out / "registry"
    shutil.copytree(root / "target/pr-07/registry", registry, dirs_exist_ok=True)
    cargo = [
        sys.executable,
        root / "scripts/cargo-v4.py",
        "build",
        "--target",
        "wasm32-wasip3",
        "--offline",
        "--locked",
    ]
    run(*cargo, "-p", "fastgentic-ai-capabilities", "--bin", "network-incident")
    wasm = registry / "network-incident.wasm"
    run(wt, "strip", guest / wasm.name, "-o", wasm)
    caps = json.loads((example / "application.json").read_bytes())["capabilities"]
    lookup = json.loads((example / "dispatch.json").read_bytes())["capabilities"][
        "lookup"
    ]
    for kind, cap in [("sor", "topology"), ("knowledge", "playbooks")]:
        p = registry / (kind + ".extension.json")
        manifest = json.loads(p.read_bytes())
        manifest["permissions"] = caps[cap]["permissions"]
        write(p, manifest)
    kind = "network.incident@1"
    write(
        registry / "incident.extension.json",
        dict(
            id=kind,
            definition_schema={
                "type": "object",
                "properties": {
                    "kind": {"const": kind},
                    "config": {
                        "oneOf": [
                            {"const": c["config"]} for c in (caps["incident"], lookup)
                        ]
                    },
                    "permissions": {"type": "array"},
                },
                "required": ["kind", "config"],
            },
            runtime=dict(
                path=wasm.name,
                sha256=sha(wasm),
                world="fastgentic:runtime/application@0.1.0",
            ),
            input_schema={
                "type": "object",
                "properties": {
                    "node": {"type": "string", "minLength": 1, "maxLength": 48}
                },
                "required": ["node"],
                "additionalProperties": False,
            },
            output_schema={"type": "object"},
            effects="calls",
            execution="checkpointed",
            permissions=sorted(
                set(caps["incident"]["permissions"] + lookup["permissions"])
            ),
            requires=[],
            bindings={},
            lowering=None,
            conformance=["network-incident"],
        ),
    )
    compiler = native / "fastgentic-compiler"
    for name in ("application", "dispatch"):
        run(compiler, "build", example / (name + ".json"), registry, out / name)
    definition = json.loads((example / "profile.json").read_bytes())
    registered = {"providers": {}, "adapters": {}}
    for name in ["registry", "ai-registry", "mcp-registry", "protocol-registry"]:
        for k, v in json.loads(
            (root / f"examples/infrastructure/{name}.json").read_bytes()
        ).items():
            registered[k].update(v)
    selected = [registered["adapters"][a] for a in definition["adapters"]] + [
        registered["providers"][k][v] for k, v in definition["providers"].items()
    ]
    flags = sorted({f for e in selected for f in e["features"]})
    run(*cargo, "-p", "fastgentic-local-infrastructure", "--features", ",".join(flags))
    run(compiler, "embed-definition", example / "profile.json", out / "definition.wat")
    run(wt, "parse", out / "definition.wat", "-o", out / "definition.wasm")
    pieces = {
        "data": out / "definition.wasm",
        "local": guest / "local-infrastructure.wasm",
        "sqlite": sqlite or root / "target/pr-09/guests/sqlite-provider.wasm",
    }
    path = out / "infrastructure.wasm"
    run(
        tools / "wac/bin/wac",
        "compose",
        root / "examples/infrastructure/local.wac",
        "-o",
        path,
        *[
            s
            for name, file in pieces.items()
            for s in ("--dep", f"fastgentic:{name}={file}")
        ],
    )
    for file in (
        path,
        out / "application/application.wasm",
        out / "dispatch/application.wasm",
    ):
        run(wt, "validate", "--features", "all", file)
    print(
        json.dumps(
            {
                **pins,
                "network": sha(out / "application/application.wasm"),
                "dispatch": sha(out / "dispatch/application.wasm"),
                "infrastructure": sha(path),
            }
        )
    )


if __name__ == "__main__":
    build()
