"""Check a frozen compiler with a larger manifest catalogue and a deliberately insufficient budget."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

parser=argparse.ArgumentParser()
parser.add_argument("qualified",type=Path)
base=parser.parse_args().qualified.resolve()
compiler=base/"fastgentic-compiler"
digest=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
before=digest(compiler)
with tempfile.TemporaryDirectory(dir=base) as tmp:
    root=Path(tmp)
    registry=root/"registry"
    registry.mkdir()
    original=json.loads((base/"registry/case01.extension.json").read_bytes())
    runtime=original["runtime"]["path"]
    (registry/runtime).write_bytes((base/"registry"/runtime).read_bytes())
    for i in range(65):
        manifest={**original,"id":f"budget.kind{i}@1"}
        (registry/f"{i}.extension.json").write_text(json.dumps(manifest))
    source=root/"source.json"
    source.write_text(json.dumps(dict(schema_version="1.0",application_id="budget",version="1",
        capabilities={"entry":{"kind":"budget.kind64@1","config":{}}})))
    cmd=[compiler,"build",source,registry,root/"product"]
    rejected=subprocess.run(cmd,capture_output=True,text=True,timeout=30,
                            env=dict(os.environ,FASTGENTIC_REGISTRY_BYTE_BUDGET="16"))
    assert rejected.returncode==1 and "file size limit" in rejected.stderr,rejected.stderr
    subprocess.run(cmd,check=True,timeout=180,env=dict(os.environ,FASTGENTIC_REGISTRY_BYTE_BUDGET="1048576"))
    assert digest(compiler)==before
    print(json.dumps(dict(registered_manifests=65,runtime_implementations=1,compiler_sha256=before,
                          rejected_budget_bytes=16,accepted_budget_bytes=1048576)))
