"""A2A to MCP travel qualification with independent inspection of both databases."""
from contextlib import contextmanager
import argparse
import asyncio
import json
import os
from pathlib import Path
import socket
import sqlite3
import sys
import tempfile
import time
from urllib.request import urlopen

from task_lookup import request, pb
from travel_site import TravelSite, root
from executions import process


async def journey(site, port, case, option, decision, interactive=False):
    task = (
        await request(
            site,
            port,
            site.run_config,
            lambda c: c.send_message(
                pb.SendMessageRequest(
                    configuration=pb.SendMessageConfiguration(return_immediately=True),
                    message=pb.Message(
                        message_id="open-" + case,
                        role=pb.ROLE_USER,
                        parts=[pb.Part(text=case)],
                    ),
                )
            ),
        )
    ).task
    eid = task.id

    async def observe():
        result = await request(
            site,
            port,
            site.read_config,
            lambda c: c.get_task(pb.GetTaskRequest(id=eid)),
        )
        assert result.context_id == task.context_id and result.id == eid
        return result

    def advance():
        for _ in range(20):
            r = site.call("resume", site.run_config, "api", eid)
            if r["status"] != "runnable":
                return r
        raise RuntimeError("step budget")

    for actor in ("traveller", "manager"):
        if actor == "manager" and option == "train-1840":
            continue
        value = option if actor == "traveller" else decision
        wait = advance()
        if wait["subscription"] == "effects":
            with sqlite3.connect(site.work / "state/executions.sqlite") as db:
                print(
                    "Journal:",
                    db.execute(
                        "SELECT effect_id,target,state FROM effects WHERE execution=?",
                        (eid,),
                    ).fetchall(),
                    flush=True,
                )
        assert (
            wait["status"] == "waiting" and wait["subscription"] == actor + "_decision"
        ), wait
        assert (await observe()).status.state == pb.TASK_STATE_INPUT_REQUIRED
        if interactive:
            if actor == "traveller":
                with sqlite3.connect(site.work / "sql/business.sqlite") as db:
                    offers, policy, explanation = db.execute(
                        "SELECT offers,policy,explanation FROM case_research WHERE case_id=?",
                        (case,),
                    ).fetchone()
                print(json.loads(policy)["text"], explanation, sep="\n")
                for offer in json.loads(offers):
                    print(
                        f"{offer['option']}   London {offer['arrival']}   £{offer['fare_gbp']}"
                    )
                options = [o["option"] for o in json.loads(offers)]
            else:
                options = ["approve", "reject"]
            while value not in options:
                value = input(f"Synthetic {actor} ({' / '.join(options)}): ").strip()
            if actor == "traveller":
                option = value
            else:
                decision = value
        args = [
            eid,
            str(wait["revision"]),
            wait["subscription"],
            case + "-" + actor,
            site.payload({"choice": value}),
        ]
        wrong = "manager" if actor == "traveller" else "traveller"
        site.call("deliver", site.run_config, wrong, *args, denied=True)
        with sqlite3.connect(site.work / "bookings.sqlite") as supplier:
            assert supplier.execute(
                "SELECT count(*) FROM bookings WHERE case_id=?", (case,)
            ).fetchone() == (0,)
        receipt = site.call("deliver", site.run_config, actor, *args)
        assert site.call("deliver", site.run_config, actor, *args) == receipt
    done = advance()
    assert done["status"] == "completed", done
    final = await observe()
    assert final.status.state == pb.TASK_STATE_COMPLETED
    output = json.loads(final.artifacts[0].parts[0].text)
    assert output == json.loads(done["output_json"]) and output["choice"] == option
    expected = "rejected" if decision == "reject" else "booked"
    assert output["booking_status"] == (
        "not_booked" if expected == "rejected" else expected
    )
    assert (
        json.loads(output["policy"])["id"] == "travel-fares"
        and output["recommendation"] == "train-1840"
    )
    with sqlite3.connect(site.work / "sql/business.sqlite") as db:
        assert db.execute(
            "SELECT status FROM disruption WHERE case_id=?", (case,)
        ).fetchone() == (expected,)
        assert db.execute(
            "SELECT offers,policy FROM case_research WHERE case_id=?", (case,)
        ).fetchone() == (output["offers"], output["policy"])
    with sqlite3.connect(site.work / "bookings.sqlite") as supplier:
        assert supplier.execute(
            "SELECT option FROM bookings WHERE case_id=?", (case,)
        ).fetchall() == ([] if expected == "rejected" else [(option,)])
    print(
        case,
        expected,
        "A2A result, policy citation and both stores verified",
        flush=True,
    )


@contextmanager
def dependencies(site):
    work = site.work
    with process(
        ["ollama", "serve"],
        work / "model.log",
        {
            **os.environ,
            "OLLAMA_HOST": "127.0.0.1:49312",
            "OLLAMA_MODELS": str(root / "target/pr-07/embedding-models"),
            "OLLAMA_NO_CLOUD": "1",
        },
    ) as model, process(
        [
            sys.executable,
            root / "scripts/reference-examples/travel/mcp/peer.py",
            work / "research.json",
        ],
        work / "research.log",
    ) as research, process(
        [
            sys.executable,
            root / "scripts/reference-examples/travel/mcp/peer.py",
            work / "booking.json",
        ],
        work / "booking.log",
    ) as supplier:
        for _ in range(80):
            if any(p.poll() is not None for p in (model, research, supplier)):
                raise RuntimeError("local peer failed to start")
            try:
                with urlopen("http://127.0.0.1:49312/api/tags", timeout=1) as r:
                    assert any(
                        m["digest"]
                        == "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef"
                        for m in json.load(r)["models"]
                    )
                for peer_port in (49313, 49314):
                    with socket.create_connection(("127.0.0.1", peer_port), timeout=1):
                        pass
                break
            except OSError:
                time.sleep(0.25)
        else:
            raise TimeoutError("local dependencies")
        policy = (
            (root / "examples/travel/approval/travel-fares.txt").read_text().strip()
        )
        if not (work / "policy.ready").exists():
            site.call(
                "run",
                site.index_config,
                "indexer",
                "policy-index",
                "local.policy-index@1",
                site.payload(
                    dict(
                        op="upsert",
                        id="travel-fares",
                        expected=0,
                        access="travel",
                        text=policy,
                    )
                ),
            )
            (work / "policy.ready").touch()
        yield


async def main():
    with tempfile.TemporaryDirectory() as tmp, socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
        sock.close()
        site = TravelSite(Path(tmp), port)
        with dependencies(site):
            for args in [
                ("TR1", "train-1840", None),
                ("TR2", "flight-1930", "approve"),
                ("TR3", "flight-1930", "reject"),
            ]:
                await journey(site, port, *args)


if __name__ == "__main__":
    asyncio.run(asyncio.wait_for(main(), 2400))
