"""Verify authenticated durable decisions with a signed, non-travel application."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import Site, binding


def check(work):
    site = Site(work, embedded_infrastructure=root / "target/pr-15/infrastructure.wasm")
    site.ids["reviewer"] = {
        "actor": "reviewer",
        "tenant": "synthetic",
        "scopes": ["deliver:invoice_decision", "invoke:review"],
    }
    site.ids["other_reviewer"] = {**site.ids["reviewer"], "actor": "other"}
    site.ids["noc"]["scopes"].append("invoke:review")
    site.deploy["identities"] = site.ids
    signed = site.sign(
        "invoice",
        root / "target/pr-15/invoice/application.wasm",
        {"review": binding("review", "invoice_exception.review@1", [])},
        False,
    )
    site.deploy["routes"].update(signed["routes"])
    cfg = site.config("invoice", ["review"], durable=True)
    self_review = site.call(
        "run",
        cfg,
        "reviewer",
        "review",
        "invoice_exception.review@1",
        site.payload({"invoice": "INV-SELF"}),
    )
    assert self_review["status"] == "failed" and self_review["failure"] == "denied"
    task = site.call(
        "run",
        cfg,
        "noc",
        "review",
        "invoice_exception.review@1",
        site.payload({"invoice": "INV-9"}),
    )
    assert task["status"] == "waiting" and task["subscription"] == "invoice_decision"

    def event(receipt, key, choice):
        return [
            task["execution"],
            str(receipt["revision"]),
            "invoice_decision",
            key,
            site.payload({"choice": choice}),
        ]

    site.call("deliver", cfg, "visitor", *event(task, "denied", "approve"), denied=True)
    for producer, key, choice in [
        ("other_reviewer", "wrong", "approve"),
        ("reviewer", "invalid", "unknown"),
    ]:
        site.call("deliver", cfg, producer, *event(task, key, choice))
        task = site.call("resume", cfg, "noc", task["execution"])
        assert task["status"] == "waiting"
    # Two independent native processes submit different answers at the same revision.
    submissions = [
        event(task, "approve-race", "approve"),
        event(task, "reject-race", "reject"),
    ]

    def deliver(args):
        return subprocess.run(
            [site.host, "deliver", cfg, "reviewer", *args],
            capture_output=True,
            text=True,
            timeout=120,
        )

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(deliver, submissions))
    winners = [i for i, result in enumerate(results) if result.returncode == 0]
    assert len(winners) == 1, [r.returncode for r in results]
    winner = winners[0]
    first = json.loads(results[winner].stdout)
    assert site.call("deliver", cfg, "reviewer", *submissions[winner]) == first
    stale = subprocess.run(
        [site.host, "deliver", cfg, "reviewer", *event(task, "stale", "approve")],
        capture_output=True,
        text=True,
        timeout=90,
    )
    assert stale.returncode != 0 and "event delivery failed Conflict" in stale.stderr
    final = site.call("resume", cfg, "noc", task["execution"])
    assert json.loads(final["output_json"]) == {
        "invoice": "INV-9",
        "decision": ["approve", "reject"][winner],
    }
    print(
        "Durable invoice review passed owner, grant, answer, concurrent delivery, replay and stale-revision checks"
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(tmp))
