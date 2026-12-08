"""Prove that a route-level cancel grant alone cannot cancel another actor's research."""
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


def exercise(work, read_records=None):
    with tempfile.TemporaryDirectory(dir=work.parent) as name:
        base = Path(name)
        config = json.loads((work / "durable.json").read_bytes())
        if read_records:
            rows = read_records()
        else:
            with sqlite3.connect(
                f"{(work/'state/executions.sqlite').as_uri()}?mode=ro", uri=True
            ) as source:
                (base / "state").mkdir()
                with sqlite3.connect(base / "state/executions.sqlite") as clone:
                    source.backup(clone)
                    rows = [
                        json.loads(raw)
                        for raw, in clone.execute("SELECT record FROM executions")
                    ]
        (root,) = [
            r for r in rows if r["route"] == "research" and r["status"] == "cancelled"
        ]
        # This test invokes the native cancellation ingress, which needs only the store.
        config["routes"] = {"state": config["routes"]["state"]}
        if not read_records:
            config["routes"]["state"]["files"][0]["path"] = str(base / "state")
        config["identities"]["engine"]["scopes"].append("cancel:research")
        deployment = base / "deployment.json"
        deployment.write_text(json.dumps(config))
        for actor, revision, reason in (
            ("engine", root["revision"], "Denied"),
            ("reviewer", 0, "Conflict"),
        ):
            run = subprocess.run(
                [
                    work / "qualified-host",
                    "cancel",
                    deployment,
                    actor,
                    root["id"],
                    str(revision),
                ],
                capture_output=True,
                text=True,
                timeout=120,
            )
            assert run.returncode == 1 and run.stderr.strip().endswith(
                "cancel failed " + reason
            ), run.stderr
            print(actor, root["id"], revision, run.returncode, reason, flush=True)
        if read_records:
            assert next(r for r in read_records() if r["id"] == root["id"]) == root
            return
        with sqlite3.connect(base / "state/executions.sqlite") as clone:
            found = clone.execute(
                "SELECT record FROM executions WHERE id=?", (root["id"],)
            ).fetchone()
            assert json.loads(found[0]) == root


if __name__ == "__main__":
    exercise(Path(sys.argv[1]).resolve())
