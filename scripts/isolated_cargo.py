"""Give a generated, standalone Cargo workspace its dependencies from the root catalogue."""
import json
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[1]
CATALOG = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["dependencies"]


def workspace_dependencies(names):
    lines = ["[workspace.dependencies]"]
    for name in sorted(names):
        spec = CATALOG[name]
        if isinstance(spec, dict):
            fields = dict(spec)
            if "path" in fields:
                fields["path"] = str(ROOT / fields["path"])
            value = "{ " + ", ".join(f"{k} = {json.dumps(v)}" for k, v in fields.items()) + " }"
        else:
            value = json.dumps(spec)
        lines.append(f"{name} = {value}")
    return "\n".join(lines) + "\n"
