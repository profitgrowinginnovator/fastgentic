"""Compare compiler metadata to production signed admission at two independent instance limits."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("build", type=Path)
parser.add_argument("--size", type=int, default=32)
base_args = parser.parse_args()
base = base_args.build.resolve()
folder = base / str(base_args.size)
entry = f"case{base_args.size:02}"
req = json.loads((folder / "application.resources.json").read_bytes())
counts = req["requirements"]
digest = hashlib.sha256((folder / "application.wasm").read_bytes()).hexdigest()
assert digest == req["sha256"]
rows = []
with tempfile.TemporaryDirectory(dir=base) as tmp:
    work = Path(tmp)
    for name in ("application.wasm", "application.release.json", "input.json"):
        shutil.copyfile(folder / name, work / name)
    deployment = json.loads((folder / "deployment.json").read_bytes())
    policy = json.loads((root / "examples/infrastructure/resource-policy.json").read_bytes())
    deployment["resource_policy"] = policy
    store = policy["application"]["store"]
    for component_delta, core_delta in [(-1, 0), (0, -1), (0, 0)]:
        store["component_instances"] = counts["component_instances"] + component_delta
        store["instances"] = counts["core_instances"] + core_delta
        config = work / "deployment.json"
        config.write_text(json.dumps(deployment))
        r = subprocess.run([base / "fastgentic-host", "run", config, "tester", entry,
                            "scale@1", work / "input.json"], capture_output=True, text=True, timeout=300)
        if component_delta or core_delta:
            assert r.returncode == 1 and "exclusive resource unavailable" in r.stderr, r
        else:
            assert r.returncode == 0 and json.loads(r.stdout) == {"implementation": entry}, r
        rows.append(dict(component_limit=store["component_instances"], core_limit=store["instances"],
                         exit=r.returncode, stdout=r.stdout.strip(), stderr=r.stderr.strip()))
    # The one-kind fixture also tests operator policy on the build path.
    store["component_instances"] = 1
    config = work / "compiler-policy.json"
    config.write_text(json.dumps(store))
    r = subprocess.run([base / "fastgentic-compiler", "build", base/"1/source.json", base/"registry",
                        work/"rejected"], capture_output=True, text=True, timeout=120,
                       env=dict(os.environ, FASTGENTIC_COMPILER_STORE_POLICY=str(config)))
    assert r.returncode == 1 and "incompatible component ABI" in r.stderr, r
    report = dict(sha256=digest, metadata=counts, host=rows, compiler_rejection=r.stderr.strip())
    (base / "evidence" / f"signed-limit-{base_args.size}.json").write_text(json.dumps(report, indent=2)+"\n")
    print(json.dumps(report))
