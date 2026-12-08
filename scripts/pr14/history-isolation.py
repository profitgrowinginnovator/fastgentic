"""Exercise the observer route directly with owner, other actor and other tenant."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import Site

with tempfile.TemporaryDirectory() as tmp:
    site = Site(
        Path(tmp),
        embedded_infrastructure=root / "target/pr-14/embedded-infrastructure.wasm",
    )
    flow = site.config("business", ["topology", "sql"], durable=True)
    execution = site.call(
        "run",
        flow,
        "noc",
        "topology",
        "network.topology@1",
        site.payload({"node": "edge-a"}),
    )["execution"]
    config = site.config("observer", ["history"])
    cfg = json.loads(config.read_bytes())
    cfg["identities"]["foreign"] = {**cfg["identities"]["noc"], "tenant": "foreign"}
    config.write_text(json.dumps(cfg))
    for actor in ("noc", "visitor", "foreign"):
        result = subprocess.run(
            [
                site.host,
                "run",
                config,
                actor,
                "history",
                "local.execution-history@1",
                site.payload({"op": "observe", "execution": execution, "after": None}),
            ],
            capture_output=True,
            text=True,
            timeout=120,
        )
        print(actor, result.returncode, result.stderr.strip(), flush=True)
        if actor == "noc":
            assert result.returncode == 0, result.stderr
            assert json.loads(result.stdout)["snapshot"]["execution"] == execution
        else:
            assert result.returncode != 0 and not result.stdout
