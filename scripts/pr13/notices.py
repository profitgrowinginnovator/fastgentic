"""Copy the upstream notices for the target's native closure and bundled tool crates."""
import json
import os
from pathlib import Path
import shutil
import subprocess


def collect(root, dest, triple):
    cargo = [
        "cargo",
        os.getenv("FASTGENTIC_BUILD_TOOLCHAIN", "+1.97.0-aarch64-apple-darwin"),
    ]
    meta = json.loads(
        subprocess.check_output(
            [
                *cargo,
                "metadata",
                "--offline",
                "--locked",
                "--format-version",
                "1",
                "--filter-platform",
                triple,
            ],
            cwd=root,
        )
    )
    nodes = {x["id"]: x for x in meta["resolve"]["nodes"]}
    packages = {x["id"]: x for x in meta["packages"]}
    todo = [
        k
        for k, p in packages.items()
        if p["name"]
        in {
            "fastgentic",
            "fastgentic-host",
            "fastgentic-compiler",
            "fastgentic-local-infrastructure",
            "fastgentic-sqlite-provider",
            "fastgentic-records",
            "fastgentic-router",
        }
    ]
    seen = set()
    while todo:
        k = todo.pop()
        if k in seen:
            continue
        seen.add(k)
        todo.extend(nodes[k]["dependencies"])
    info = []
    for k in sorted(seen):
        p = packages[k]
        if not p["source"]:
            continue
        info.append({s: p[s] for s in ("name", "version", "license", "source")})
        folder = Path(p["manifest_path"]).parent
        for f in folder.iterdir():
            if f.is_file() and f.name.upper().startswith(
                ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")
            ):
                output = dest / (p["name"] + "-" + p["version"]) / f.name
                output.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(f, output)
    dest.mkdir(parents=True, exist_ok=True)
    (dest / "packages.json").write_text(json.dumps(info, indent=2) + "\n")
