"""Use public commands to invoke three previously qualified reference applications."""
import json
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import time
from acceptance import service, run

root = Path(__file__).resolve().parents[2]
cli = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import Site

sys.path.insert(0, str(root / "scripts/pr09"))
import durable_review, with_model


def project(work, label, route):
    run(cli, "init", label, cwd=work)
    p = work / label
    cfg = json.loads((p / "fastgentic.json").read_bytes())
    cfg["public"] = {label + "." + route: route}
    cfg["scopes"] = ["invoke:" + route]
    (p / "fastgentic.json").write_text(json.dumps(cfg))
    return p


def invoke(p, alias, data):
    (p / "case.json").write_text(json.dumps(data))
    return json.loads(run(cli, "invoke", alias, "--input", "case.json", cwd=p))


with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    p = project(work, "invoice", "validate")
    run(
        cli,
        "build",
        root / "examples/invoice/application.json",
        "-o",
        "invoice.wasm",
        cwd=p,
    )
    with service(cli, p, "invoice.wasm"):
        result = invoke(p, "invoice.validate", {"approved": True})
        assert json.loads(result["output_json"]) == {"approved": True}
    print("invoice", result, flush=True)
    p = project(work, "network", "topology")
    data = work / "site"
    data.mkdir()
    s = Site(data)
    cfg = s.config("cli-network", ["topology", "sql"], True)
    wasm = Path(s.deploy["routes"]["topology"]["component"])
    with service(cli, p, wasm, "--deployment", cfg, "--identity", "noc"):
        result = invoke(p, "network.topology", {"node": "edge-a"})
        assert json.loads(result["output_json"])["engineer"] == "field-tech"
    print("network", result, flush=True)


def human(work, dep, versions):
    p = project(work, "conveyancing", "review")
    cfg = json.loads(dep.read_bytes())
    wasm = Path(cfg["routes"]["review"]["component"])
    with service(cli, p, wasm, "--deployment", dep, "--identity", "engine"):
        result = invoke(
            p,
            "conveyancing.review",
            {
                "case_id": "case",
                "original": versions["original"],
                "deadline": int(time.time() * 1000) + 3600000,
            },
        )
        assert (
            result["status"] == "waiting" and result["subscription"] == "review-case"
        ), result
    with sqlite3.connect(work / "state/executions.sqlite") as db:
        effects = db.execute(
            "select target,state from effects where execution=?", (result["execution"],)
        ).fetchall()
        assert ("model", "receipt") in effects and (
            "workforce",
            "receipt",
        ) in effects, effects
    print("conveyancing", result, effects, flush=True)


durable_review.host = root / "target/pr-11/runtime/fastgentic-host"
with_model.main(lambda work: durable_review.exercise(work, on_deployment=human))
