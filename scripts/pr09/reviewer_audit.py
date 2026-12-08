"""Check reviewer ownership and cancellation against a persisted synthetic case."""
import json
from pathlib import Path
import sqlite3
import sys


def verify(database):
    with sqlite3.connect(f"{database.as_uri()}?mode=ro", uri=True) as db:
        records = {}
        for (raw,) in db.execute("SELECT record FROM executions WHERE tenant='acme'"):
            record = json.loads(raw)
            records[record["id"]] = record
        events = [
            json.loads(raw)
            for raw, in db.execute("SELECT payload FROM outbox WHERE tenant='acme'")
        ]
    verify_records(records, events)


def verify_records(records, events):
    (case,) = [
        r
        for r in records.values()
        if r["route"] == "review" and r["status"] != "failed"
    ]
    assert case["parent"] is None and case["actor"] == "engine"
    roots = [r for r in records.values() if r["route"] == "research"]
    assert len(roots) == 2
    for root in roots:
        request = json.loads(root["input_json"])
        assert root["actor"] == "reviewer" and root["parent"] is None
        assert (
            request["task"] == case["id"]
            and request["case_id"] == json.loads(case["input_json"])["case_id"]
        )
        (child,) = [r for r in records.values() if r["parent"] == root["id"]]
        assert child["actor"] == root["actor"]
        if root["status"] == "cancelled":
            cancellations = {
                e["execution"]
                for e in events
                if e["kind"] == "cancelled" and e["actor"] == root["actor"]
            }
            assert (
                cancellations == {root["id"], child["id"]}
                and child["status"] == "cancelled"
            )
            assert case["id"] not in cancellations
            print(
                "Reviewer cancellation audit",
                sorted(cancellations),
                "case",
                case["id"],
                case["status"],
            )
    assert any(r["status"] == "cancelled" for r in roots)


if __name__ == "__main__":
    verify(Path(sys.argv[1]).resolve())
