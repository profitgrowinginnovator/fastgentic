"""Exercise A2A GetTask with signed, single-request workers across process replacement."""
import asyncio
import json
import os
from pathlib import Path
import socket
import sys
import tempfile

import httpx
from a2a.client.transports.jsonrpc import JsonRpcTransport
from a2a.types import a2a_pb2 as pb
from a2a.utils.errors import TaskNotFoundError

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import Site, binding, mount
from protocols import StartingHost


async def request(site, port, config, operation):
    proc = await asyncio.create_subprocess_exec(
        site.host,
        "run",
        config,
        "api",
        "a2a",
        "adapter.a2a@1",
        site.payload({"listen": f"127.0.0.1:{port}"}),
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE,
        env={**os.environ, "RAYON_NUM_THREADS": "2"},
    )
    url = f"http://127.0.0.1:{port}/rpc"
    try:
        async with httpx.AsyncClient(
            transport=StartingHost(),
            trust_env=False,
            timeout=120,
            headers={"Authorization": "Bearer " + site.token, "A2A-Version": "1.0"},
        ) as http:
            response = await operation(
                JsonRpcTransport(http, pb.AgentCard(), url, True)
            )
        _, err = await asyncio.wait_for(proc.communicate(), 120)
        assert proc.returncode == 0, err.decode()
        return response
    finally:
        if proc.returncode is None:
            proc.kill()
            await proc.wait()


async def main():
    with tempfile.TemporaryDirectory() as tmp, socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
        sock.close()
        site = Site(
            Path(tmp),
            [port],
            embedded_infrastructure=root / "target/pr-15/infrastructure.wasm",
        )
        cfg = site.config("submit", ["a2a", "topology", "sql"], durable=True)
        lookup_scopes = [
            "delegate:topology",
            "fs:history",
            "execution:observe-own",
            *[
                s
                for s in site.ids["api"]["scopes"]
                if s.startswith(("tcp:listen:", "http:token-sha256:"))
            ],
        ]
        site.ids["api"]["scopes"] = ["invoke:a2a", *lookup_scopes]
        read = site.work / "lookup.json"
        lookup = site.sign(
            "read-only",
            root / "target/pr-15/infrastructure.wasm",
            {
                "a2a": binding(
                    "a2a",
                    "adapter.a2a@1",
                    lookup_scopes,
                    [mount("fs:history", site.work / "state", "/data", True)],
                )
            },
            True,
        )
        read.write_text(
            json.dumps(
                {**site.deploy, "identities": site.ids, "routes": lookup["routes"]}
            )
        )
        submitted = (
            await request(
                site,
                port,
                cfg,
                lambda client: client.send_message(
                    pb.SendMessageRequest(
                        configuration=pb.SendMessageConfiguration(
                            return_immediately=True
                        ),
                        message=pb.Message(
                            message_id="ticket",
                            role=pb.ROLE_USER,
                            parts=[pb.Part(text="edge-a")],
                        ),
                    )
                ),
            )
        ).task

        async def lookup(client):
            return await client.get_task(pb.GetTaskRequest(id=submitted.id))

        before = await request(site, port, read, lookup)
        assert before.id == submitted.id and before.context_id == submitted.context_id
        assert before.status.state == pb.TASK_STATE_WORKING
        done = site.call("resume", cfg, "api", submitted.id)
        assert done["status"] == "completed", done
        after = await request(site, port, read, lookup)
        assert (
            after.status.state == pb.TASK_STATE_COMPLETED
            and after.context_id == submitted.context_id
        )
        assert json.loads(after.artifacts[0].parts[0].text) == json.loads(
            done["output_json"]
        )
        # Missing, non-delegated and inaccessible tasks have a uniform wire result.
        for task_id, tenant in [
            ("missing-task", ""),
            (submitted.context_id, ""),
            (submitted.id, "foreign"),
        ]:
            try:
                await request(
                    site,
                    port,
                    read,
                    lambda c: c.get_task(pb.GetTaskRequest(id=task_id, tenant=tenant)),
                )
            except TaskNotFoundError:
                pass
            else:
                raise AssertionError("Unexpected disclosure for unavailable task")
        other = json.loads(read.read_bytes())
        other["identities"]["api"]["actor"] = "different-owner"
        foreign = site.work / "other-owner.json"
        foreign.write_text(json.dumps(other))
        try:
            await request(site, port, foreign, lookup)
        except TaskNotFoundError:
            pass
        else:
            raise AssertionError("Foreign owner read a task")
        print(
            "A2A SDK submitted a task, observed working, and recovered its completed result across workers"
        )


if __name__ == "__main__":
    asyncio.run(asyncio.wait_for(main(), 480))
