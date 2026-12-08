"""Exercise a signed, durable human review across independent offline host invocations."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import sqlite3
import subprocess
import tempfile
import time

root = Path(__file__).resolve().parents[2]
out = root / "target/pr-09"
evidence = root / "docs/evidence/pr-09/editor"
host = Path(os.environ.get("FASTGENTIC_REVIEW_HOST", out / "research-host"))
pack = runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"]


def write(path, value):
    path.write_text(json.dumps(value))


def exercise(work, enterprise=None, on_deployment=None):
    check_host = work / "qualified-host"
    shutil.copyfile(enterprise["host"] if enterprise else host, check_host)
    check_host.chmod(0o700)
    print("host", hashlib.sha256(check_host.read_bytes()).hexdigest(), flush=True)
    locks = [
        json.loads((out / folder / "lock.json").read_bytes())
        for folder in ["human-profile", "audited-profile"]
    ]
    assert (
        locks[0]["sqlite"] != locks[1]["sqlite"]
        and locks[0]["application"]
        == locks[1]["application"]
        == hashlib.sha256(
            (out / "application/application.wasm").read_bytes()
        ).hexdigest()
    )
    versions = json.loads((evidence / "editor.json").read_bytes())
    state = work / "state"
    workforce = work / "workforce"
    editor = work / "editor"
    if not enterprise:
        state.mkdir()
    workforce.mkdir()
    editor.mkdir()
    shutil.copytree(evidence, editor / "case")
    db = sqlite3.connect(workforce / "workforce.db")
    db.executescript(
        (root / "components/providers/sqlite/workforce/schema.sql").read_text()
    )
    for actor in ("reviewer", "peer", "supervisor"):
        db.execute("INSERT INTO worker VALUES ('acme',?,'firm',1,1)", (actor,))
        db.execute(
            "INSERT INTO qualification VALUES ('acme',?,'EW','review')", (actor,)
        )
        db.execute("INSERT INTO clearance VALUES ('acme',?,'case')", (actor,))
    db.execute(
        "INSERT INTO offer VALUES ('acme','transfer','case','firm','EW','review',4102444800000,0,NULL)"
    )
    db.execute(
        "INSERT INTO review(tenant,task,original) VALUES ('acme','transfer',?)",
        (versions["original"],),
    )
    db.commit()
    db.close()
    capabilities = json.loads((out / "application/definition.json").read_bytes())[
        "capabilities"
    ]
    caps = capabilities["review"]["permissions"]
    research = capabilities["research"]["permissions"]
    model = ["model:assess", "tcp:connect:127.0.0.1:49273"]
    manage = ["fs:state", "execution-store.manage"]
    if enterprise:
        manage = ["fs:execution-store", "execution-store.manage"]
        model = ["model:assess"]
    humans = ["fs:workforce", "workforce:claim", "workforce:human"]
    collaboration = ["fs:workforce", "workforce:collaborate:case", "fs:editor:case"]
    scopes = {
        "engine": ["invoke:review", *caps],
        "reviewer": ["invoke:research", "cancel:research", *research, *humans],
        "peer": ["invoke:workforce", *humans, "workforce:peer"],
        "editor": ["invoke:workforce", *collaboration],
        "supervisor": ["invoke:workforce", *humans, "workforce:supervise"],
        "notify": ["deliver:review-case"],
        "store": ["invoke:state", *manage],
    }
    identities = {k: dict(actor=k, tenant="acme", scopes=v) for k, v in scopes.items()}

    def mount(scope, path, guest_path, read_only=False):
        return dict(
            scope=scope, path=str(path), guest_path=guest_path, read_only=read_only
        )

    key = work / "key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )

    def package(wasm, bindings, name):
        write(work / "bindings", {"identities": identities, "routes": bindings})
        write(
            work / "lock", {"composed": hashlib.sha256(wasm.read_bytes()).hexdigest()}
        )
        folder = work / name
        pack(
            wasm,
            work / "lock",
            work / "bindings",
            key,
            "fixture",
            "acme",
            4102444800000,
            folder,
        )
        deploy = json.loads((folder / "deployment.json").read_text())
        for r in deploy["routes"].values():
            for field in ("component", "release"):
                r[field] = str(folder / r[field])
        return deploy

    def binding(cap, contract, grants, files=[]):
        return dict(capability=cap, contract=contract, max_grants=grants, files=files)

    infra_routes = {
        "model": binding("model", "local.model@1", model),
        "state": binding(
            "execution-store",
            "local.execution-store@1",
            manage,
            [mount("fs:state", state, "/data")],
        ),
        "workforce": binding(
            "workforce",
            "workforce.claim@1",
            sorted(
                set(
                    humans
                    + collaboration
                    + [
                        "workforce:peer",
                        "workforce:supervise",
                        "workforce:research",
                        "workforce:verify-claim",
                        "workforce:offer:case",
                        "workforce:collect:case",
                    ]
                )
            ),
            [
                mount("fs:workforce", workforce, "/data"),
                mount("fs:editor:case", editor, "/editor", True),
            ],
        ),
    }
    if enterprise:
        for route, directory, endpoint, scopes in [
            ("model", enterprise["model"], enterprise["endpoint"], model),
            ("state", state, enterprise["pg_endpoint"], manage),
        ]:
            infra_routes[route].update(
                max_grants=[*scopes, "tcp:connect:" + endpoint],
                files=[mount(scopes[0], directory, "/binding", True)],
                provider_transport=dict(endpoint=endpoint, required_scopes=scopes),
            )
        infra = replacement = package(enterprise["wasm"], infra_routes, "infra")
    else:
        infra = package(
            out / "human-profile/infrastructure.wasm", infra_routes, "infra"
        )
        replacement = package(
            out / "audited-profile/infrastructure.wasm", infra_routes, "replacement"
        )
    app = package(
        out / "application/application.wasm",
        {
            "review": binding("review", "conveyancing.review@1", caps),
            "research-agent": binding(
                "research-agent",
                "conveyancing.research-agent@1",
                capabilities["research-agent"]["permissions"],
            ),
            "research": binding("research", "conveyancing.research@1", research),
        },
        "app",
    )
    app["routes"]["review"]["infrastructure"] = False
    app["routes"]["research"]["infrastructure"] = False
    app["routes"]["research-agent"]["infrastructure"] = False
    limits = dict(fuel=600000000 if enterprise else 200000000, deadline_ms=60000, dispatch_depth=8)
    direct = work / "direct.json"
    durable = work / "durable.json"

    def deploy(profile):
        write(
            direct,
            {
                **profile,
                "identities": {
                    k: {
                        **v,
                        "scopes": [g for g in v["scopes"] if g != "workforce:research"],
                    }
                    for k, v in identities.items()
                },
                "routes": {"workforce": profile["routes"]["workforce"]},
                "execution_limits": limits,
            },
        )
        write(
            durable,
            {
                **profile,
                "routes": {**profile["routes"], **app["routes"]},
                "execution_limits": limits,
                "execution_store": dict(
                    route="state",
                    contract="local.execution-store@1",
                    identity="store",
                    policy_ref="local",
                ),
            },
        )

    deploy(infra)
    if on_deployment is not None:
        return on_deployment(work, durable, versions)

    def call(*args, error=None):
        start = time.monotonic()
        proc = subprocess.run(
            [check_host, *args],
            timeout=240,
            capture_output=True,
            text=True,
            env=dict(os.environ, RAYON_NUM_THREADS="4"),
        )
        print(
            args[0],
            args[2],
            round(time.monotonic() - start, 2),
            proc.returncode,
            proc.stdout.strip(),
            flush=True,
        )
        if error:
            assert (
                proc.returncode == 1
                and json.loads(proc.stderr.splitlines()[-1])["code"] == error
            ), proc.stderr
            return None
        assert proc.returncode == 0, proc.stderr
        return json.loads(proc.stdout)

    def input_file(payload):
        path = work / "input.json"
        write(path, payload)
        return path

    request = {
        "case_id": "case",
        "original": versions["original"],
        "deadline": int(time.time() * 1000) + 3600000,
    }
    expired = call(
        "run",
        durable,
        "engine",
        "review",
        "conveyancing.review@1",
        input_file({**request, "deadline": 1}),
    )
    assert expired["status"] == "failed" and expired["failure"] == "timeout"
    waiting = call(
        "run", durable, "engine", "review", "conveyancing.review@1", input_file(request)
    )
    assert (
        waiting["status"] == "waiting" and waiting["subscription"] == "review-case"
    ), waiting
    task = waiting["execution"]

    deploy(replacement)

    def act(actor, payload, error=None):
        return call(
            "run",
            direct,
            actor,
            "workforce",
            "workforce.claim@1",
            input_file(payload),
            error=error,
        )

    def review(rev, op, **fields):
        return {
            "task": task,
            "revision": rev,
            "original": versions["original"],
            "action": {"op": op, **fields},
        }

    def transfer(rev, op):
        return {
            "task": "transfer",
            "revision": rev,
            "original": versions["original"],
            "action": {"op": op},
        }

    assert act("reviewer", {"task": "transfer", "revision": 0})["revision"] == 1
    assert act("reviewer", transfer(1, "escalate"))["phase"] == "escalated"
    assert act("supervisor", transfer(2, "release"))["revision"] == 3
    assert act("peer", {"task": "transfer", "revision": 3})["revision"] == 4
    act("reviewer", transfer(4, "open"), error="denied")
    with sqlite3.connect(workforce / "workforce.db") as admin:
        admin.execute("UPDATE worker SET active=0 WHERE tenant='acme' AND actor='peer'")
    act("peer", transfer(4, "open"), error="denied")
    with sqlite3.connect(workforce / "workforce.db") as admin:
        admin.execute("UPDATE worker SET active=1 WHERE tenant='acme' AND actor='peer'")
    assert act("reviewer", {"task": task, "revision": 0})["revision"] == 1

    act(
        "reviewer",
        review(1, "record_research", case_id="case", child="invented", result={}),
        error="denied",
    )

    def start_research(crash=False):
        cmd = {
            "task": task,
            "case_id": "case",
            "original": versions["original"],
            "revision": 1,
        }
        if crash:
            binary = Path(
                os.environ.get(
                    "FASTGENTIC_CRASH_HOST", out / "release-probe/fastgentic-host"
                )
            )
            with (work / "checkpoint.log").open("w+") as log, subprocess.Popen(
                [
                    binary,
                    "run",
                    durable,
                    "reviewer",
                    "research",
                    "conveyancing.research@1",
                    input_file(cmd),
                ],
                stdout=log,
                stderr=subprocess.STDOUT,
                env={
                    **os.environ,
                    "RAYON_NUM_THREADS": "4",
                    "FASTGENTIC_TEST_CRASH_STAGE": "after-checkpoint",
                },
            ) as proc:
                try:
                    deadline = time.monotonic() + 240
                    while (
                        "CRASH_PROBE after-checkpoint"
                        not in (work / "checkpoint.log").read_text()
                    ):
                        if proc.poll() is not None or time.monotonic() > deadline:
                            raise RuntimeError((work / "checkpoint.log").read_text())
                        time.sleep(0.1)
                finally:
                    if proc.poll() is None:
                        proc.kill()
                    proc.wait(timeout=5)
                assert proc.returncode == -9
            if enterprise:
                rows = [r for r in enterprise["records"]() if r["status"] == "waiting"]
            else:
                with sqlite3.connect(state / "executions.sqlite") as db:
                    rows = [
                        json.loads(raw)
                        for raw, in db.execute(
                            "SELECT record FROM executions WHERE status='Waiting'"
                        )
                    ]
            (record,) = [
                r
                for r in rows
                if r["actor"] == "reviewer"
                and r["route"] == "research"
                and r["parent"] is None
            ]
            assert (
                record["subscription"].startswith("child:")
                and json.loads(record["input_json"])["case_id"] == "case"
            )
            print(
                "SIGKILL after reviewer checkpoint",
                proc.returncode,
                record["id"],
                record["subscription"],
                flush=True,
            )
            return dict(execution=record["id"], subscription=record["subscription"])
        result = call(
            "run",
            durable,
            "reviewer",
            "research",
            "conveyancing.research@1",
            input_file(cmd),
        )
        assert result["status"] == "waiting", result
        return result

    cancelled = start_research()
    assert (
        call(
            "cancel",
            durable,
            "reviewer",
            cancelled["execution"],
            str(cancelled["revision"]),
        )["status"]
        == "cancelled"
    )
    runpy.run_path(str(root / "scripts/pr09/check-cancellation.py"))["exercise"](
        work, enterprise["records"] if enterprise else None
    )
    separate = start_research(crash=True)
    child = separate["subscription"].removeprefix("child:")
    assert call("resume", durable, "reviewer", child)["status"] == "completed"
    assert (
        call("resume", durable, "reviewer", separate["execution"])["status"]
        == "completed"
    )
    assert (
        act("editor", {"op": "import_review", "task": task, "case_id": "case"})[
            "reviewed"
        ]
        == versions["reviewed"]
    )
    from workspace import save_draft

    current_revision = 2

    def view():
        value = act("reviewer", review(current_revision, "open"))
        return dict(
            value,
            case_id="case",
            comparison=versions,
            task=task,
            allowed=["draft", "research", "escalate", "release"],
        )

    def commit(body):
        nonlocal current_revision
        value = act("reviewer", body)
        assert value["revision"] == 3 and body["action"]["op"] == "draft"
        current_revision = value["revision"]
        return value

    save_draft(
        root,
        json.loads((out / "application/definition.json").read_bytes()),
        view,
        commit,
    )
    assert (
        act("reviewer", review(3, "submit", reviewed=versions["reviewed"]))["phase"]
        == "submitted"
    )
    assert (
        act("peer", review(4, "peer_approve", reviewed=versions["reviewed"]))["phase"]
        == "completed"
    )
    event = [
        "deliver",
        durable,
        "notify",
        task,
        str(waiting["revision"]),
        "review-case",
        "completed-1",
        input_file({}),
    ]
    delivered = call(*event)
    assert delivered["status"] == "runnable" and call(*event) == delivered
    end = call("resume", durable, "engine", task)
    assert end["status"] == "completed", end
    receipt = json.loads(end["output_json"])
    import jsonschema

    jsonschema.validate(receipt, capabilities["review"]["output_schema"])
    print("receipt validated against signed output schema", flush=True)
    assert (
        receipt["original"],
        receipt["reviewed"],
        receipt["reviewer"],
        receipt["peer"],
    ) == (versions["original"], versions["reviewed"], "reviewer", "peer")

    assert receipt["outstanding_enquiries"] == [
        "Has the seller confirmed the amended period?"
    ]
    assert receipt["structured_findings"] == [
        dict(
            document=versions["original"],
            reviewed=versions["reviewed"],
            author="reviewer",
            text="Inspection period amended in the synthetic contract.",
        )
    ]
    with sqlite3.connect(workforce / "workforce.db") as audit:
        assert audit.execute(
            "SELECT actor FROM review_history WHERE task=? AND action='claim'", (task,)
        ).fetchall() == [("reviewer",)]
        findings = audit.execute(
            "SELECT actor,execution,child,result FROM research WHERE task=? AND case_id='case'",
            (task,),
        ).fetchone()
        assert findings[:3] == ("reviewer", separate["execution"], child)
        for raw in [
            findings[3],
            audit.execute(
                "SELECT analysis FROM case_analysis WHERE task=?", (task,)
            ).fetchone()[0],
        ]:
            report = json.loads(raw)
            print("model finding", json.dumps(report, sort_keys=True), flush=True)
            assert (
                report["response"]["finding"] == "short_inspection_period"
                and report["response"]["decision"] == "review"
            )
            assert (
                report["model"]
                == "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a"
                and report["tokens"]["output"] > 0
            )
    from reviewer_audit import verify

    if enterprise:
        from reviewer_audit import verify_records

        records = enterprise["records"]()
        verify_records({r["id"]: r for r in records}, enterprise["events"]())
        assert not (state / "executions.sqlite").exists()
    else:
        verify(state / "executions.sqlite")
        with sqlite3.connect(state / "executions.sqlite") as audit:
            records = [
                json.loads(row[0])
                for row in audit.execute("SELECT record FROM executions")
            ]
    child_record = next(r for r in records if r["id"] == child)
    assert set(child_record["delegated_scopes"]) == {
        "invoke:research-agent",
        "invoke:model",
        "model:assess",
        "invoke:workforce",
        "workforce:verify-claim",
        "fs:workforce",
        "tcp:connect:127.0.0.1:49273",
    }
    assert [r["status"] for r in records if r["parent"] == cancelled["execution"]] == [
        "cancelled"
    ]
    for r in records:
        print("audit", r["id"], r["parent"], r["actor"], r["status"], flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        exercise(Path(tmp))
