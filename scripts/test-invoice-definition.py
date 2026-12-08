"""Check the executable compiler rejects invalid relationships, mappings and loop types."""
from copy import deepcopy
from qualification_binaries import binary
import json
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
out = root / "target/pr-06"
source = json.loads((root / "examples/invoice/application.json").read_bytes())
compiler = binary(root, "fastgentic-compiler")
registry = out / "registry"
cases = [
    ("unknown-key", ["save","config","entities","supplier","key"], "unknown"),
    ("missing-output", ["save","config","outputs"], {"id":"id"}),
    ("loop-input", ["intake","config","steps",2,"items"], "approved"),
    ("invalid-schema", ["intake","input_schema"], {"type":"string"}),
    ("scope-elevation", ["intake","permissions"], ["fs:secrets"]),
]
for name, path, invalid in cases:
    definition = deepcopy(source)
    entry = path[0]
    definition["capabilities"] = {entry: definition["capabilities"][entry]}
    definition["exports"] = {entry: {"protocols": []}}
    node = definition["capabilities"]
    for key in path[:-1]:
        node = node[key]
    node[path[-1]] = invalid
    path = out / (name + ".json")
    path.write_text(json.dumps(definition))
    result = subprocess.run([compiler, "build", path, registry, out / name],
                            capture_output=True, text=True, timeout=180)
    assert result.returncode == 1, (name, result)
    message = result.stderr.strip()
    expected = {"scope-elevation": "invalid definition: permission exceeds registered ceiling",
                "invalid-schema": "invalid definition: incompatible registered contract"}
    assert message == expected.get(name, "sandbox lowering failed"), (name, message)
    print(name, message, flush=True)
