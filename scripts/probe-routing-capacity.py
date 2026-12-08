"""Measure whether the qualified local runtime can instantiate a four-kind application."""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
base = root / "target/pr-07"
base.mkdir(exist_ok=True, parents=True)
with tempfile.TemporaryDirectory(dir=base) as temp:
    work = Path(temp)
    registry = work / "registry"
    registry.mkdir()
    prior = root / "target/pr-06/registry"
    for name in ["router.json", "capability-router.wasm"]:
        (registry / name).write_bytes((prior / name).read_bytes())
    runtime = prior / "flow-runtime.wasm"
    (registry / runtime.name).write_bytes(runtime.read_bytes())
    caps = {}
    for i in range(4):
        kind = f"capacity.flow{i}@1"
        cfg = dict(id=kind, runtime=dict(world="fastgentic:runtime/application@0.1.0",
                   path=runtime.name, sha256=hashlib.sha256(runtime.read_bytes()).hexdigest()),
                   definition_schema={"type":"object"}, input_schema={}, output_schema={},
                   lowering=None, requires=[], bindings={}, permissions=[], effects="pure",
                   execution="deterministic", conformance=["capacity"])
        (registry / f"kind{i}.extension.json").write_text(json.dumps(cfg))
        caps[f"step{i}"] = dict(kind=kind, config=dict(fields={"answer":"integer"}, inputs=[],
                               steps=[dict(op="set", into="answer", value=1)], outputs={"answer":"answer"}))
    source = work / "application.json"
    source.write_text(json.dumps(dict(schema_version="1.0", application_id="routing-capacity",
                                      version="1", capabilities=caps)))
    result = subprocess.run([root/"target/debug/fastgentic-compiler", "build", source, registry,
                             base/"four-kinds"], timeout=180)
    raise SystemExit(result.returncode)
