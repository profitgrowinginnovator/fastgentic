"""Interactive local client. The signed profile owns transitions, permissions and effects."""
import asyncio
import json
import os
from pathlib import Path
import socket
import sys
from google.protobuf import json_format

from journey import dependencies
from task_lookup import pb, request
from travel_site import TravelSite, root


async def run(site):
    bookmark = site.work / "task.json"
    if bookmark.exists():
        task = json_format.Parse(bookmark.read_text(), pb.Task())
    else:
        task = (
            await request(
                site,
                site.port,
                site.run_config,
                lambda client: client.send_message(
                    pb.SendMessageRequest(
                        configuration=pb.SendMessageConfiguration(
                            return_immediately=True
                        ),
                        message=pb.Message(
                            message_id="open-DEMO1",
                            role=pb.ROLE_USER,
                            parts=[pb.Part(text="DEMO1")],
                        ),
                    )
                ),
            )
        ).task
        staged = bookmark.with_suffix(".tmp")
        staged.write_text(json_format.MessageToJson(task))
        staged.replace(bookmark)
    print("Execution", task.id, flush=True)
    for _ in range(30):
        state = site.snapshot(task.id)
        if state["status"] == "runnable":
            site.call("resume", site.run_config, "api", task.id)
            continue
        external = await request(
            site,
            site.port,
            site.read_config,
            lambda c: c.get_task(pb.GetTaskRequest(id=task.id)),
        )
        if state["status"] == "completed":
            print(
                json.dumps(
                    json.loads(external.artifacts[0].parts[0].text),
                    indent=2,
                    ensure_ascii=False,
                )
            )
            return
        if external.status.state != pb.TASK_STATE_INPUT_REQUIRED:
            raise RuntimeError(
                f"Execution {task.id} is {state['status']}: {state['failure'] or state['subscription']}."
            )
        subscription = state["subscription"]
        record = site.case("DEMO1")
        print(json.loads(record["policy"])["text"])
        print(record["explanation"])
        if subscription == "traveller_decision":
            actor = "traveller"
            offers = json.loads(record["offers"])
            choices = [o["option"] for o in offers]
            for o in offers:
                print(f"{o['option']}  London {o['arrival']}  £{o['fare_gbp']}")
        elif subscription == "manager_decision":
            actor = "manager"
            choices = ["approve", "reject"]
            print("Traveller selected", record["choice"])
        else:
            raise RuntimeError("Unrecognized task subscription")
        value = ""
        while value not in [*choices, "cancel"]:
            value = input(
                f"Synthetic {actor} ({' / '.join([*choices, 'cancel'])}): "
            ).strip()
        if value == "cancel":
            cancelled = site.call(
                "cancel", site.run_config, "api", task.id, str(state["revision"])
            )
            if cancelled["status"] != "cancelled":
                raise RuntimeError("Cancellation did not commit")
            print("The synthetic execution owner cancelled this case before booking.")
            return
        site.call(
            "deliver",
            site.run_config,
            actor,
            task.id,
            str(state["revision"]),
            subscription,
            task.id + "-" + actor,
            site.payload({"choice": value}),
        )
    raise RuntimeError("Too many transitions")


if __name__ == "__main__":
    os.umask(0o077)
    work = (
        Path(sys.argv[1]).resolve()
        if len(sys.argv) > 1
        else root / "target/pr-15/session"
    )
    work.mkdir(mode=0o700, parents=True, exist_ok=True)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with (work / "session.lock").open("a") as lock:
        import fcntl

        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise SystemExit("Another client is operating this local session.")
        site = TravelSite(work, port)
        with dependencies(site):
            asyncio.run(run(site))
