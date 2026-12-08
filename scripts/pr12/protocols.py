"""Exercise real A2A and AG-UI clients, scoped authorization and concurrent cold workers."""
import asyncio
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

import httpx
from ag_ui.core import Event, RunAgentInput
from a2a.client.transports.jsonrpc import JsonRpcTransport
from a2a.types import a2a_pb2 as pb
from pydantic import TypeAdapter
from fixture import Site


class StartingHost(httpx.AsyncHTTPTransport):
    async def handle_async_request(self, request):
        end = time.monotonic() + 105
        while True:
            try:
                return await super().handle_async_request(request)
            except httpx.ConnectError:
                if time.monotonic() >= end:
                    raise
                await asyncio.sleep(0.2)


async def exercise(site, port, case):
    route = "ag-ui" if case.startswith("ui") else "a2a"
    identity = "limited" if case == "grant" else "api"
    cfg = site.config(f"{case}-{port}", [route, "topology", "sql"], durable=True)
    server = await asyncio.create_subprocess_exec(
        site.host,
        "run",
        cfg,
        identity,
        route,
        "adapter." + route + "@1",
        site.payload({"listen": f"127.0.0.1:{port}"}),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env={**os.environ, "RAYON_NUM_THREADS": "2"},
    )
    addr = f"http://127.0.0.1:{port}"
    headers = {
        "Authorization": "Bearer " + ("x" * 40 if case == "bad-key" else site.token),
        "A2A-Version": "1.0",
    }
    begin = time.monotonic()
    result = {"node": "edge-a", "link": "down", "engineer": "field-tech"}
    try:
        async with httpx.AsyncClient(
            transport=StartingHost(), timeout=120, headers=headers, trust_env=False
        ) as http:
            if case in ("send", "task"):
                sdk = JsonRpcTransport(http, pb.AgentCard(), addr + "/rpc", True)
                response = await sdk.send_message(
                    pb.SendMessageRequest(
                        configuration=pb.SendMessageConfiguration(
                            return_immediately=case == "task"
                        ),
                        message=pb.Message(
                            message_id="ask",
                            role=pb.ROLE_USER,
                            parts=[pb.Part(text="edge-a")],
                        ),
                    )
                )
                if case == "task":
                    assert response.task.status.state == pb.TASK_STATE_SUBMITTED
                    task = response.task.id
                    assert task.startswith("child-")
                else:
                    assert (
                        response.message.role == pb.ROLE_AGENT
                        and json.loads(response.message.parts[0].text) == result
                    )
            elif route == "ag-ui":
                msg = RunAgentInput.model_validate(
                    {
                        "threadId": "noc",
                        "runId": str(port),
                        "messages": [
                            {
                                "id": "query",
                                "role": "user",
                                "content": "" if case == "ui-error" else "edge-a",
                            }
                        ],
                        "state": {},
                        "tools": [],
                        "context": [],
                        "forwardedProps": {},
                    }
                )
                events = []
                received = []
                async with http.stream(
                    "POST",
                    addr + "/agent",
                    json=msg.model_dump(by_alias=True, mode="json", exclude_none=True),
                ) as res:
                    assert (
                        res.status_code == 200
                        and res.headers["content-type"] == "text/event-stream"
                    )
                    async for line in res.aiter_lines():
                        if line.startswith("data: "):
                            received.append(time.monotonic())
                            events.append(TypeAdapter(Event).validate_json(line[6:]))
                types = [e.type.value for e in events]
                print(
                    case,
                    types,
                    "first-to-last seconds",
                    round(received[-1] - received[0], 4),
                    flush=True,
                )
                assert events[0].run_id == str(port)
                if case == "ui-error":
                    assert types == ["RUN_STARTED", "RUN_ERROR"], types
                else:
                    assert types == [
                        "RUN_STARTED",
                        "TEXT_MESSAGE_START",
                        "TEXT_MESSAGE_CONTENT",
                        "TEXT_MESSAGE_END",
                        "RUN_FINISHED",
                    ], types
                    assert (
                        json.loads(events[2].delta) == result
                        and events[-1].thread_id == "noc"
                    )
            else:
                params = {
                    "message": {
                        "messageId": "ask",
                        "role": "ROLE_USER",
                        "parts": [{"text": "edge-a"}],
                    }
                }
                if case == "tenant":
                    params["tenant"] = "foreign"
                response = await http.post(
                    addr + "/rpc",
                    json={
                        "jsonrpc": "2.0",
                        "id": 3,
                        "method": "SendMessage",
                        "params": params,
                    },
                )
                if case == "bad-key":
                    assert response.status_code == 403
                else:
                    assert response.json()["error"]["code"] == (
                        -32602 if case == "tenant" else -32603
                    ), response.text
        stdout, stderr = await asyncio.wait_for(server.communicate(), 30)
        assert server.returncode == 0, stderr.decode()
        assert json.loads(stdout)["status"] == "completed", stdout
        if case == "task":
            done = await asyncio.to_thread(site.call, "resume", cfg, identity, task)
            assert (
                done["status"] == "completed"
                and json.loads(done["output_json"]) == result
            )
        print(case, round(time.monotonic() - begin, 3), json.loads(stdout), flush=True)
    finally:
        if server.returncode is None:
            server.kill()
            await server.wait()


async def main():
    ports = []
    for _ in range(3):
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            ports.append(sock.getsockname()[1])
    assert len(set(ports)) == 3
    with tempfile.TemporaryDirectory(prefix="fastgentic-pr12-") as tmp:
        sites = []
        for port in ports:
            work = Path(tmp) / str(port)
            work.mkdir()
            sites.append(Site(work, [port]))
        batches = (
            ["send", "ui", "ui"],
            ["tenant", "bad-key", "grant"],
            ["task", "ui-error"],
        )
        if sys.argv[1:]:
            batches = (sys.argv[1:],)
            if len(batches[0]) > len(ports) or any(
                case
                not in {"send", "ui", "tenant", "bad-key", "grant", "task", "ui-error"}
                for case in batches[0]
            ):
                raise ValueError("expected up to three named protocol cases")
        for cases in batches:
            start = time.monotonic()
            await asyncio.wait_for(
                asyncio.gather(
                    *(exercise(site, p, c) for site, p, c in zip(sites, ports, cases))
                ),
                180,
            )
            print(
                "batch",
                cases,
                "seconds",
                round(time.monotonic() - start, 3),
                flush=True,
            )


if __name__ == "__main__":
    asyncio.run(main())
