"""Compare the engine translator's component and core instance counts on signed scale artifacts."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("components", type=Path)
base = parser.parse_args().components.resolve()
target = root / "target/count-probe"
manifest = root / "spikes/component-counts/Cargo.toml"
subprocess.run([sys.executable, root / "scripts/cargo-v4.py", "build",
                "--manifest-path", manifest, "--target-dir", target, "--locked", "--offline"],
               check=True, timeout=300)
probe = target / "debug/fastgentic-component-count-probe"
rows = []
for case in json.loads((base / "evidence/scaling.json").read_bytes())["rows"]:
    path = base / str(case["kinds"]) / "application.wasm"
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    assert digest == case["sha256"]
    first = subprocess.check_output([probe, path, str(2**32-1)], text=True, timeout=60)
    pieces = re.fullmatch(r"expanded_component_instances=(\d+) core_instances=(\d+) limit=\d+\n", first)
    components, cores = map(int, pieces.groups())
    for maximum, expected in [(components-1, 1), (components, 0)]:
        result = subprocess.run([probe, path, str(maximum)], capture_output=True, text=True, timeout=60)
        assert result.returncode == expected, result.stderr
        rows.append(dict(kinds=case["kinds"], sha256=digest, component_instances=components,
                         core_instances=cores, maximum=maximum, exit=result.returncode, stdout=result.stdout.strip()))
(base / "evidence/component-counts.json").write_text(json.dumps(rows, indent=2)+"\n")
print(json.dumps(rows))
