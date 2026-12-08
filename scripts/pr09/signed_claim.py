"""Run the workforce claim contract on the retained PR-06A host."""
from pathlib import Path
import hashlib
import json
import os
import runpy
import sqlite3
import argparse
import subprocess
import tempfile

root = Path(__file__).resolve().parents[2]
wasm = Path(os.environ.get("FASTGENTIC_WORKFORCE_WASM",root / "target/pr-09/workforce.wasm"))
host = Path(os.environ.get("FASTGENTIC_REVIEW_HOST",root / "target/pr-06a-production/fastgentic-host"))
contract = "workforce.claim@1"


def write(file, value):
    file.write_text(json.dumps(value))


def prepare(work, wasm=wasm, editor_folder=None):
    scopes = ["invoke:workforce", "workforce:claim", "fs:workforce"]
    data = work / "data"
    data.mkdir()
    db = sqlite3.connect(data / "workforce.db")
    db.executescript(
        (root / "components/providers/sqlite/workforce/schema.sql").read_text()
    )
    db.execute("INSERT INTO worker VALUES ('fixture','reviewer','firm',1,1)")
    db.execute("INSERT INTO qualification VALUES ('fixture','reviewer','EW','review')")
    db.execute("INSERT INTO clearance VALUES ('fixture','reviewer','case')")
    db.execute(
        "INSERT INTO offer VALUES ('fixture','task','case','firm','EW','review',4102444800000,0,NULL)"
    )
    db.execute("INSERT INTO offer VALUES ('fixture','past','case','firm','EW','review',1,1,'reviewer')")
    proof = root / "docs/evidence/pr-09/editor"
    versions = json.loads((proof / "editor.json").read_text())
    for name in ("original", "reviewed"):
        assert (
            hashlib.sha256((proof / (name + ".docx")).read_bytes()).hexdigest()
            == versions[name]
        )
    db.execute("INSERT INTO worker VALUES ('fixture','peer','firm',1,1)")
    db.execute("INSERT INTO qualification VALUES ('fixture','peer','EW','review')")
    db.execute("INSERT INTO clearance VALUES ('fixture','peer','case')")
    db.execute(
        "INSERT INTO review(tenant,task,original) VALUES ('fixture','task',?)",
        (versions["original"],),
    )
    db.execute(
        "INSERT INTO document_version VALUES ('fixture','task',?,?)",
        (versions["original"], versions["reviewed"]),
    )
    db.commit()
    db.close()
    key = work / "fixture.key"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key],
        check=True,
        timeout=10,
    )
    release = work / "signed"
    write(work / "lock", {"composed": hashlib.sha256(wasm.read_bytes()).hexdigest()})
    write(
        work / "bindings",
        {
            "routes": {
                "workforce": {
                    "capability": "workforce",
                    "contract": contract,
                    "max_grants": scopes + ["workforce:human", "workforce:peer"],
                    "files": [
                        {
                            "scope": "fs:workforce",
                            "path": str(data),
                            "guest_path": "/data",
                            "read_only": False,
                        }
                    ],
                }
            },
            "identities": {
                actor: {
                    "actor": actor,
                    "tenant": "fixture",
                    "scopes": scopes
                    + ["workforce:human"]
                    + (["workforce:peer"] if actor == "peer" else []),
                }
                for actor in ("reviewer", "other", "peer")
            },
        },
    )
    if editor_folder:
        bindings = json.loads((work / "bindings").read_bytes())
        route = bindings["routes"]["workforce"]
        editor_scopes = ["workforce:collaborate:case", "fs:editor:case"]
        route["max_grants"].append("workforce:list")
        for principal in bindings["identities"].values():
            principal["scopes"].append("workforce:list")
        route["max_grants"].extend(editor_scopes)
        route["files"].append(dict(scope="fs:editor:case",path=str(editor_folder),guest_path="/editor",read_only=True))
        bindings["identities"]["editor"] = dict(actor="editor",tenant="fixture",scopes=["invoke:workforce","fs:workforce",*editor_scopes])
        write(work / "bindings", bindings)
    package = runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"]
    package(
        wasm,
        work / "lock",
        work / "bindings",
        key,
        "fixture",
        "fixture",
        4102444800000,
        release,
    )

    return release, versions


def run(work, audited=False):
    release, versions = prepare(work)
    data = work / "data"
    def review(revision, op, **fields):
        return {
            "task": "task",
            "revision": revision,
            "original": versions["original"],
            "action": {"op": op, **fields},
        }

    for actor, payload, error in [
        ("other", {"task": "task", "revision": 0}, "denied"),
        (
            "reviewer",
            {"task": "task", "revision": 0, "actor": "reviewer"},
            "invalid-input",
        ),
        ("reviewer", {"task": "task", "revision": 0}, None),
        ("reviewer", {"task": "task", "revision": 0}, "denied"),
        ("reviewer", review(1, "draft", findings="Synthetic term amended"), None),
        ("reviewer", review(2, "submit", reviewed="0" * 64), "conflict"),
        ("reviewer", review(2, "submit", reviewed=versions["reviewed"]), None),
        (
            "reviewer",
            review(3, "peer_approve", reviewed=versions["reviewed"]),
            "denied",
        ),
        ("peer", review(3, "peer_approve", reviewed=versions["reviewed"]), None),
    ]:
        write(work / "input", payload)
        result = subprocess.run(
            [
                host,
                "run",
                release / "deployment.json",
                actor,
                "workforce",
                contract,
                work / "input",
            ],
            text=True,
            capture_output=True,
            timeout=120,
            env=dict(os.environ, RAYON_NUM_THREADS="4"),
        )
        print(
            actor,
            result.returncode,
            result.stdout.strip(),
            result.stderr.strip(),
            flush=True,
        )
        if error:
            assert (
                result.returncode == 1
                and json.loads(result.stderr.splitlines()[-1])["code"] == error
            ), (result.stderr, error)
        elif "action" in payload:
            assert (
                result.returncode == 0
                and json.loads(result.stdout)["revision"] == payload["revision"] + 1
            ), result.stderr
        else:
            assert result.returncode == 0 and json.loads(result.stdout) == {
                "task": "task",
                "revision": 1,
            }
    db = sqlite3.connect(data / "workforce.db")
    assert db.execute("SELECT assignee,revision FROM offer WHERE task='task'").fetchone() == (
        None,
        4,
    )
    assert db.execute("SELECT phase,reviewer,peer,reviewed FROM review").fetchone() == (
        "completed",
        "reviewer",
        "peer",
        versions["reviewed"],
    )
    assert db.execute("SELECT count(*) FROM review_history").fetchone() == (4 if audited else 3,)
    actors = db.execute("SELECT actor FROM review_history WHERE action='claim'").fetchall()
    assert actors == ([("reviewer",)] if audited else [])
    db.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--audited", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temporary:
        run(Path(temporary),args.audited)
