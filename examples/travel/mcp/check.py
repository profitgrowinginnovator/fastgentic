"""Exercise the synthetic supplier using the official MCP client and two server lifetimes."""
import argparse
import asyncio
from contextlib import contextmanager
import json
from pathlib import Path
import secrets
import socket
import subprocess
import sys
import tempfile
import time

import httpx
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client


@contextmanager
def peer(config, port):
    with subprocess.Popen([sys.executable, Path(__file__).with_name("peer.py"), config]) as proc:
        try:
            for _ in range(100):
                if proc.poll() is not None:
                    raise RuntimeError("travel supplier exited during startup")
                try:
                    with socket.create_connection(("127.0.0.1", port), timeout=0.3):
                        break
                except OSError:
                    time.sleep(0.1)
            else:
                raise TimeoutError("travel supplier startup")
            yield
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()


async def call(port, token, restart):
    url = f"http://127.0.0.1:{port}/mcp"
    async with httpx.AsyncClient(headers={"Authorization": "Bearer " + token}, trust_env=False) as http:
        assert (await http.get(url, headers={"Authorization": "Bearer invalid"})).status_code == 403
        async with streamable_http_client(url, http_client=http) as (r, w, _), ClientSession(r, w) as client:
            await client.initialize()
            tools = await client.list_tools()
            assert {t.name for t in tools.tools} == {"flight_status", "search_alternatives", "book_option"}
            if not restart:
                status = await client.call_tool("flight_status", {"flight": "FG101"})
                assert status.structuredContent["status"] == "cancelled"
                results = await client.call_tool("search_alternatives", {"flight": "FG101"})
                assert {o["fare_gbp"] for o in results.structuredContent["offers"]} == {145, 385}
            receipt = await client.call_tool("book_option", {"case_id": "C1", "option": "train-1840"})
            assert receipt.structuredContent["reference"] == "DEMO-C1"
            conflict = await client.call_tool("book_option", {"case_id": "C1", "option": "flight-1930"})
            assert conflict.isError


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--signed-client", action="store_true", help="also use the qualified host and outbound WASI profile")
args = parser.parse_args()
with tempfile.TemporaryDirectory() as tmp, socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    token = secrets.token_urlsafe(32)
    config = Path(tmp) / "settings.json"
    config.write_text(json.dumps({"port": port, "bearer": token}))
    for restart in (False, True):
        with peer(config, port):
            asyncio.run(asyncio.wait_for(call(port, token, restart), timeout=30))
            if restart and args.signed_client:
                from signed_client import exercise
                exercise(Path(tmp), port, token)
print("Passed MCP authentication, status, search, booking replay after restart and conflicting retry")
