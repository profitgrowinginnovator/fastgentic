"""Run the signed invoice with isolated model weights, then resume with the model service stopped."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import socket
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from urllib.request import build_opener, ProxyHandler

root = Path(__file__).resolve().parents[1]
out = root / "target/pr-07"
evidence = out / "findings-evidence"
evidence.mkdir(parents=True, exist_ok=True)
freeze = Path(
    os.environ.get("FASTGENTIC_FROZEN_BINARIES", root / "target/pr-06a-production")
)
pins = json.loads((root / "docs/evidence/pr-06a/scaling.json").read_bytes())["frozen"]
if os.environ.get("FASTGENTIC_QUALIFICATION_PINS"):
    pins = json.loads(Path(os.environ["FASTGENTIC_QUALIFICATION_PINS"]).read_bytes())
for name, expected in pins.items():
    assert hashlib.sha256((freeze / name).read_bytes()).hexdigest() == expected


def write(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def deployment(work, signing_key_der=None):
    app = out / "invoice-ai/application.wasm"
    infra = out / "profile/local-ai.wasm"
    definition = json.loads((app.parent / "definition.json").read_bytes())
    net = "tcp:connect:127.0.0.1:49271"
    manage = ["fs:execution-store", "execution-store.manage"]
    models = ["model:assess", net]
    reads = ["fs:policy-index", "index:read", "index:write", "document:finance", net]
    # Same public fixture identity as the Rust integration test. All key files live in the temporary directory.
    key = work / "fixture.der"
    key.write_bytes(signing_key_der if signing_key_der is not None else
                    bytes.fromhex("302e020100300506032b657004220420") + bytes([42]) * 32)
    public = subprocess.check_output(
        ["openssl", "pkey", "-in", key, "-inform", "DER", "-pubout", "-outform", "DER"]
    )[-32:]
    routes = {}
    for route, scopes in [
        ("assess", definition["capabilities"]["assess"]["permissions"]),
        ("policy", definition["capabilities"]["policy"]["permissions"]),
        ("execution-store", manage),
        ("model", models),
        ("policy-index", reads),
    ]:
        application = route in ("assess", "policy")
        wasm = app if application else infra
        contract = ("invoice." if application else "local.") + route + "@1"
        manifest = json.dumps(
            dict(
                schema=1,
                abi="fastgentic:runtime/application@0.1.0",
                sha256=hashlib.sha256(wasm.read_bytes()).hexdigest(),
                tenant="acme",
                capability=route,
                contract=contract,
                max_grants=sorted(scopes),
                valid_until_unix_ms=4102444800000,
            ),
            separators=(",", ":"),
        )
        (work / "message").write_text(manifest)
        sig = subprocess.check_output(
            [
                "openssl",
                "pkeyutl",
                "-sign",
                "-rawin",
                "-keyform",
                "DER",
                "-inkey",
                key,
                "-in",
                work / "message",
            ]
        )
        release = route + ".release.json"
        write(
            work / release,
            dict(key_id="fixture", manifest=manifest, signature=sig.hex()),
        )
        files = (
            [dict(scope="fs:" + route, path=route, guest_path="/data", read_only=False)]
            if route in ("execution-store", "policy-index")
            else []
        )
        routes[route] = dict(
            component=str(wasm),
            release=release,
            infrastructure=not application,
            files=files,
        )
    config = dict(
        trust_roots={
            "fixture": dict(
                public_key=public.hex(),
                valid_until_unix_ms=4102444800000,
                revoked=False,
            )
        },
        identities={
            "user": dict(
                actor="alice",
                tenant="acme",
                scopes=[
                    "invoke:assess",
                    *definition["capabilities"]["assess"]["permissions"],
                ],
            ),
            "store": dict(
                actor="alice", tenant="acme", scopes=["invoke:execution-store", *manage]
            ),
        },
        routes=routes,
        execution_limits=dict(fuel=200000000, deadline_ms=40000, dispatch_depth=8),
        execution_store=dict(
            route="execution-store",
            contract="local.execution-store@1",
            identity="store",
            policy_ref="local-ai",
        ),
    )
    write(work / "deployment.json", config)


def collect_model_receipts(db, predictions):
    receipts = {}
    retrieved = {}
    for case in predictions:
        rows = db.execute(
            "SELECT state,receipt FROM effects WHERE tenant=? AND execution=? AND target=?",
            ("acme", "eval-" + case["id"], "model"),
        ).fetchall()
        if case["category"] == "malformed":
            assert rows == []
            continue
        assert len(rows) == 1 and rows[0][0] == "receipt"
        model = json.loads(bytes(json.loads(rows[0][1])["completed"]))
        result = case["result"]
        assert model["model"] == result["model"] and model["tokens"] == result["tokens"]
        assert model["response"]["tool"] == result["tool"]
        assert model["response"]["finding"] == result["finding"]
        decision = (
            "review" if result["mandatory_review"] else model["response"]["decision"]
        )
        assert result["recommendation"] == decision
        receipts[case["id"]] = model
        search = db.execute(
            "SELECT receipt FROM effects WHERE tenant=? AND execution=? AND effect_id=? AND target=? AND state='receipt'",
            ("acme", "eval-" + case["id"], "1:policy-search", "policy"),
        ).fetchone()
        assert search is not None
        retrieved[case["id"]] = json.loads(bytes(json.loads(search[0])["completed"]))[
            "citations"
        ]
    write(evidence / "retrieved-cards.json", retrieved)
    write(evidence / "model-receipts.json", receipts)


def main():
    paths = {
        "application": out / "invoice-ai/application.wasm",
        "infrastructure": out / "profile/local-ai.wasm",
    }
    digests = {
        name: hashlib.sha256(path.read_bytes()).hexdigest()
        for name, path in paths.items()
    }
    addr = "127.0.0.1:49271"
    with socket.socket() as check:
        check.bind(("127.0.0.1", 49271))
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        work = Path(tmp)
        cache = work / "models"
        isolate = runpy.run_path(str(root / "scripts/probe-invoice-model.py"))[
            "isolate_cache"
        ]
        isolate(
            cache,
            Path("manifests/registry.ollama.ai/library/gemma3/latest"),
            "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
        )
        isolate(
            cache,
            Path("manifests/registry.ollama.ai/library/all-minilm/22m"),
            "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef",
            out / "embedding-models",
        )
        deployment(work)
        env = dict(
            os.environ,
            OLLAMA_HOST=addr,
            OLLAMA_MODELS=str(cache),
            OLLAMA_NO_CLOUD="1",
            OLLAMA_NOPRUNE="1",
            OLLAMA_NUM_PARALLEL="1",
        )
        server_log = work / "ollama.log"
        with server_log.open("w") as log:
            server = subprocess.Popen(
                ["ollama", "serve"], env=env, stdout=log, stderr=log
            )
            try:
                opener = build_opener(ProxyHandler({}))
                for _ in range(120):
                    if server.poll() is not None:
                        raise RuntimeError("isolated model service stopped")
                    try:
                        with opener.open(
                            "http://" + addr + "/api/version", timeout=1
                        ) as rep:
                            version = json.load(rep)["version"]
                        break
                    except OSError:
                        time.sleep(0.25)
                else:
                    raise TimeoutError("isolated model startup")
                tic = time.monotonic()
                with (evidence / "integration.log").open("w") as result:
                    subprocess.run(
                        [
                            sys.executable,
                            "scripts/cargo-v4.py",
                            "test",
                            *(
                                ["--release"]
                                if os.environ.get("FASTGENTIC_QUALIFICATION_PINS")
                                else []
                            ),
                            "-p",
                            "fastgentic-kernel",
                            "--test",
                            "invoice_ai",
                            "--locked",
                            "--offline",
                            "--",
                            "--ignored",
                            "--exact",
                            "signed_invoice_analysis",
                            "--nocapture",
                        ],
                        env=dict(os.environ, FASTGENTIC_AI_WORK=str(work)),
                        cwd=root,
                        stdout=result,
                        stderr=result,
                        timeout=1200,
                        check=True,
                    )
                integration_seconds = time.monotonic() - tic
            finally:
                server.terminate()
                try:
                    server.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait(timeout=5)
                # Store only local service endpoint/status lines; exclude process environment and model payloads.
                lines = [s for s in server_log.read_text().splitlines() if "[GIN]" in s]
                (evidence / "model-requests.log").write_text("\n".join(lines) + "\n")
        generations = sum('"/api/generate"' in l for l in lines)
        predictions = json.loads((work / "predictions.json").read_bytes())
        write(evidence / "predictions.json", predictions)
        valid = [p for p in predictions if p["result"] is not None]
        assert generations == 1 + len(valid), generations
        metrics = {}
        for group, file in [
            ("original", "evaluation-v2.json"),
            ("holdout", "evaluation-holdout.json"),
        ]:
            cases = json.loads(
                (root / "examples/invoice/knowledge" / file).read_bytes()
            )
            expected = {row[0]: row[2] for row in cases}
            rows = [p for p in predictions if p["id"] in expected]
            assert len(rows) == len(cases) == len(expected)
            assert all(p["expected"] == expected[p["id"]] for p in rows)
            positives = [p for p in rows if p["expected"] == "review"]
            negatives = [p for p in rows if p["expected"] == "clear"]
            malformed = [p for p in rows if p["expected"] == "reject"]
            assert all(p["result"] is None for p in malformed)
            tp = sum(p["result"]["recommendation"] == "review" for p in positives)
            fp = sum(p["result"]["recommendation"] == "review" for p in negatives)
            metrics[group] = dict(
                tp=tp,
                fp=fp,
                fn=len(positives) - tp,
                tn=len(negatives) - fp,
                precision=tp / (tp + fp) if tp + fp else None,
                recall=tp / len(positives),
                valid_outputs=len(positives) + len(negatives),
                malformed_rejected=len(malformed),
                median_execution_ms=statistics.median(
                    p["elapsed_ms"] for p in positives + negatives
                ),
            )
        assert sum(
            m["valid_outputs"] + m["malformed_rejected"] for m in metrics.values()
        ) == len(predictions)
        with socket.socket() as conn:
            assert (
                conn.connect_ex(("127.0.0.1", 49271)) != 0
            ), "model endpoint remained live"
        with sqlite3.connect(work / "execution-store/executions.sqlite") as db:
            sql = "SELECT effect_id,target,state,receipt FROM effects WHERE execution=? ORDER BY effect_id"
            collect_model_receipts(db, predictions)
            prior = db.execute(sql, ("ai-invoice",)).fetchall()
        model = [r for r in prior if r[1] == "model"]
        assert len(model) == 1 and model[0][2] == "receipt"
        recorded = json.loads(bytes(json.loads(model[0][3])["completed"]))
        search = [
            r for r in prior if r[1] == "policy" and r[0].endswith(":policy-search")
        ]
        assert len(search) == 1, search
        citations = json.loads(bytes(json.loads(search[0][3])["completed"]))[
            "citations"
        ]
        cited_ids = {c["id"] for c in citations}
        assert "private" not in cited_ids and "withdrawn" not in cited_ids
        assert "untrusted" in cited_ids, (
            "injection fixture did not reach the model",
            cited_ids,
        )
        tic = time.monotonic()
        resumed = subprocess.run(
            [
                freeze / "fastgentic-host",
                "resume",
                work / "deployment.json",
                "user",
                "ai-invoice",
            ],
            capture_output=True,
            text=True,
            timeout=360,
        )
        (evidence / "resume.log").write_text(resumed.stderr + resumed.stdout)
        resumed.check_returncode()
        state = json.loads(resumed.stdout)
        assert state["status"] == "completed", state
        result = json.loads(state["output_json"])
        assert result["mandatory_review"] and result["recommendation"] == "review"
        assert (
            result["model"] == recorded["model"]
            and result["tokens"] == recorded["tokens"]
        )
        assert all(
            r["id"] not in ("private", "withdrawn") and r["version"] == 1
            for r in result["citations"]
        )
        with sqlite3.connect(work / "execution-store/executions.sqlite") as db:
            after = db.execute(sql, ("ai-invoice",)).fetchall()
        assert [r for r in after if r[1] == "model"] == model
        assert set(r[1] for r in after) <= set(["policy", "policy-index", "model"])
        assert digests == {
            name: hashlib.sha256(path.read_bytes()).hexdigest()
            for name, path in paths.items()
        }
        report = dict(
            components=digests,
            evaluation=metrics,
            frozen=pins,
            ollama=version,
            live_generations=generations,
            recorded=recorded,
            integration_seconds=integration_seconds,
            offline_resume_seconds=time.monotonic() - tic,
            result=result,
            retrieved_ids=sorted(cited_ids),
            effects_before=[r[:3] for r in prior],
            effects_after=[r[:3] for r in after],
        )
        write(evidence / "report.json", report)
        print(json.dumps(report), flush=True)
        assert all(m["fn"] == 0 and m["fp"] <= 2 for m in metrics.values()), metrics


if __name__ == "__main__":
    main()
