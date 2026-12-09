"""Crash at the supplier commit boundary and recover through the signed store."""
import asyncio
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
from server import Console, TravelSite, dependencies, pb, request
from reconcile import recover


def drive(site, task, until):
    for _ in range(32):
        row = site.call("resume", site.run_config, "api", task)
        if row["status"] != "runnable":
            assert row.get("subscription") == until, row
            return row
    raise RuntimeError("transition budget")


def submit(site, case):
    return asyncio.run(
        request(
            site,
            site.port,
            site.run_config,
            lambda client: client.send_message(
                pb.SendMessageRequest(
                    configuration=pb.SendMessageConfiguration(return_immediately=True),
                    message=pb.Message(
                        message_id=case,
                        role=pb.ROLE_USER,
                        parts=[pb.Part(text="I need to leave after 17:00.")],
                    ),
                )
            ),
        )
    ).task.id


def check(work):
    site = TravelSite(work, 49315, showcase=True)
    booking_cfg = work / "booking.json"
    cfg = json.loads(booking_cfg.read_bytes())
    booking_cfg.write_text(json.dumps({**cfg, "crash_probe": True}))
    case = "CRASHRECOVERY"
    with dependencies(site):
        task = submit(site, case)
        (work / "browser-case.json").write_text(
            json.dumps({"case": case, "task": task})
        )
        first = drive(site, task, "traveller_decision")
        site.call(
            "deliver",
            site.run_config,
            "traveller",
            task,
            str(first["revision"]),
            "traveller_decision",
            "choose-flight",
            site.payload({"choice": "flight-1930"}),
        )
        before = drive(site, task, "manager_decision")
    # Restart all three dependencies and construct new bindings from disk.
    site = TravelSite(work, 49315, showcase=True)
    with dependencies(site):
        restored = Console(site).read()
        assert (
            restored["task"] == task
            and restored["execution"]["revision"] == before["revision"]
        )
        assert restored["execution"]["subscription"] == "manager_decision"
        print("Recovered the manager task after full local restart", flush=True)
        site.call(
            "deliver",
            site.run_config,
            "manager",
            task,
            str(before["revision"]),
            "manager_decision",
            "approve-flight",
            site.payload({"choice": "approve"}),
        )

        def reservations():
            with sqlite3.connect(
                (work / "bookings.sqlite").as_uri() + "?mode=ro", uri=True
            ) as db:
                return db.execute(
                    "SELECT option FROM bookings WHERE case_id=?", (case,)
                ).fetchall()

        assert not reservations()
        for _ in range(16):
            with subprocess.Popen(
                [site.host, "resume", site.run_config, "api", task],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                env={**os.environ, "RAYON_NUM_THREADS": "4"},
            ) as proc:
                deadline = time.monotonic() + 180
                while (
                    proc.poll() is None
                    and not reservations()
                    and time.monotonic() < deadline
                ):
                    time.sleep(0.1)
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(5)
                    assert reservations() == [
                        ("flight-1930",)
                    ], "worker timeout before supplier commit"
                    break
                assert proc.returncode == 0, "worker failed before crash injection"
        else:
            raise RuntimeError("Booking was never committed")
        assert site.case(case)["reference"] == ""
        with sqlite3.connect(
            (work / "state/executions.sqlite").as_uri() + "?mode=ro", uri=True
        ) as db:
            (lease,) = db.execute(
                "SELECT json_extract(record,'$.lease_until') FROM executions WHERE id=?",
                (task,),
            ).fetchone()
        remaining = max(0, lease / 1000 - time.time() + 0.25)
        assert remaining <= 302
        print(
            "Killed the worker after the external booking. Waiting for its lease to expire.",
            flush=True,
        )
        time.sleep(remaining)
        wait = site.call("resume", site.run_config, "api", task)
        assert wait["subscription"] == "effects"
        receipt = recover(site)
        assert receipt["reference"] == "DEMO-" + case
        final = drive(site, task, None)
        assert (
            final["status"] == "completed"
            and site.case(case)["reference"] == receipt["reference"]
        )
        assert reservations() == [("flight-1930",)]
        print(
            "Confirmed one external booking and one durable receipt after crash and reconciliation.",
            flush=True,
        )


if __name__ == "__main__":
    os.umask(0o077)
    if len(sys.argv) == 2:
        work = Path(sys.argv[1]).resolve()
        work.mkdir(mode=0o700)
        check(work)
    else:
        with tempfile.TemporaryDirectory() as session:
            check(Path(session))
