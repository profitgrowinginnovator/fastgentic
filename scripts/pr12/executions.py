"""Exercise cross-application delegation and the network incident with real local services."""
import contextlib
import json
import os
import runpy
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path
from fixture import Site, root, out, model_addr, peer_addr, sha


@contextlib.contextmanager
def process(cmd, log, env=None):
    with log.open("w") as stream, subprocess.Popen(
        cmd, env=env, stdout=stream, stderr=stream
    ) as proc:
        try:
            yield proc
        finally:
            proc.terminate()
            try:
                proc.wait(8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(8)


def delegate(s):
    cfg = s.config("delegation", ["lookup", "topology", "sql"], True)
    p = s.payload({"node": "edge-a"})
    for cancel in (True, False):
        parent = s.call("run", cfg, "noc", "lookup", "dispatch.lookup@1", p)
        assert parent["status"] == "waiting", parent
        child = parent["subscription"].removeprefix("child:")
        if cancel:
            s.call(
                "cancel",
                cfg,
                "visitor",
                parent["execution"],
                str(parent["revision"]),
                denied=True,
            )
            assert (
                s.call(
                    "cancel", cfg, "noc", parent["execution"], str(parent["revision"])
                )["status"]
                == "cancelled"
            )
        else:
            assert s.call("resume", cfg, "noc", child)["status"] == "completed"
            done = s.call("resume", cfg, "noc", parent["execution"])
            assert json.loads(done["output_json"])["engineer"] == "field-tech"
        with sqlite3.connect(s.work / "state/executions.sqlite") as db:
            record = json.loads(
                db.execute(
                    "select record from executions where id=?", (child,)
                ).fetchone()[0]
            )
            assert record["parent"] == parent["execution"] and record["actor"] == "noc"
            assert record["application_digest"] == sha(
                out / "application/application.wasm"
            )
            assert record["status"] == ("cancelled" if cancel else "completed")
            assert set(record["delegated_scopes"]) == {
                "invoke:topology",
                *s.caps["topology"]["permissions"],
            }
    print(
        "Cross-app digest, grant attenuation, cancellation cascade and restart verified",
        flush=True,
    )


def incident(s, invoke=None, model_directory=None):
    isolate = runpy.run_path(str(root / "scripts/probe-invoice-model.py"))[
        "isolate_cache"
    ]
    cache = model_directory or s.work / "models"
    base = Path("manifests/registry.ollama.ai/library")
    isolate(
        cache,
        base / "gemma3/latest",
        "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
    )
    isolate(
        cache,
        base / "all-minilm/22m",
        "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef",
        root / "target/pr-07/embedding-models",
    )
    env = {
        **os.environ,
        "OLLAMA_MODELS": str(cache),
        "OLLAMA_HOST": model_addr,
        "OLLAMA_NO_CLOUD": "1",
        "OLLAMA_NOPRUNE": "1",
        "OLLAMA_KEEP_ALIVE": "15m",
    }
    for addr in (model_addr, peer_addr):
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", int(addr.split(":")[1])))
    with process(["ollama", "serve"], out / "model.log", env) as model, process(
        [
            root / "target/pr-08/venv/bin/python",
            Path(__file__).with_name("peer.py"),
            s.work / "peer/connection.json",
        ],
        out / "peer.log",
    ) as peer:
        client = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        for _ in range(120):
            if model.poll() is not None or peer.poll() is not None:
                raise RuntimeError("local service exited")
            try:
                with client.open("http://" + model_addr + "/api/tags", timeout=1) as r:
                    assert len(json.load(r)["models"]) == 2
                break
            except OSError:
                time.sleep(0.25)
        else:
            raise TimeoutError("model startup")
        req = urllib.request.Request(
            "http://" + model_addr + "/api/generate",
            json.dumps(
                {
                    "model": "gemma3:latest",
                    "prompt": "",
                    "stream": False,
                    "keep_alive": "15m",
                }
            ).encode(),
        )
        with client.open(req, timeout=240) as r:
            assert json.load(r)["done"]
        populate = s.config("populate", ["policy-index"])
        result = s.call(
            "run",
            populate,
            "indexer",
            "policy-index",
            "local.policy-index@1",
            s.payload(
                dict(
                    op="upsert",
                    id="optical-link",
                    expected=0,
                    access="operations",
                    text="Inspect optical link and confirm power on site. Record a field engineer confirmation before closure.",
                )
            ),
        )
        assert result["version"] == 1, result
        routes = [
            "incident",
            "topology",
            "diagnose",
            "sql",
            "playbooks",
            "policy-index",
            "model",
            "mcp-client",
        ]
        cfg = s.config("incident", routes, True)
        if invoke:
            run = invoke(cfg)
        else:
            run = s.call(
                "run",
                cfg,
                "noc",
                "incident",
                "network.incident@1",
                s.payload({"node": "edge-a"}),
            )
        assert run["status"] == "waiting" and run["subscription"] == "field-edge-a", run
        confirm(s, cfg, run)


def confirm(s, cfg, run):
    event = [
        run["execution"],
        str(run["revision"]),
        run["subscription"],
        "inspection-1",
        s.payload({"confirmed": True}),
    ]
    s.call("deliver", cfg, "visitor", *event, denied=True)
    delivered = s.call("deliver", cfg, "field-tech", *event)
    assert s.call("deliver", cfg, "field-tech", *event) == delivered
    done = s.call("resume", cfg, "noc", run["execution"])
    receipt = json.loads(done["output_json"])
    assert done["status"] == "completed" and receipt["confirmed_by"] == "field-tech"
    assert receipt["playbook"] == "optical-link" and receipt["window"] == {
        "node": "edge-a",
        "scheduled": False,
    }
    assert receipt["tokens"]["output"] > 0 and receipt["diagnosis"].startswith(
        "Inspect optical"
    )
    print(
        "Verified field confirmation, model tokens, retrieved playbook and MCP tool result",
        receipt,
        flush=True,
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="fastgentic-pr12-") as temp:
        site = Site(Path(temp))
        {"incident": incident, "delegate": delegate}[sys.argv[1]](site)
