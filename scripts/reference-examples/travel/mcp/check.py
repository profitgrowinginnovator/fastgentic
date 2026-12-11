"""Exercise the synthetic supplier using the official MCP client and two server lifetimes."""
import argparse
import asyncio
from contextlib import contextmanager
import json
from pathlib import Path
import secrets
import socket
import sqlite3
import subprocess
import tempfile
import time

import httpx
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client


@contextmanager
def peer(config, port):
    with subprocess.Popen(["node", Path(__file__).resolve().parents[4] / "examples/travel/mcp/peer.mjs", config]) as proc:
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


async def call(port, token, wrong_token, role, restart):
    url = f"http://127.0.0.1:{port}/mcp"
    async with httpx.AsyncClient(headers={"Authorization": "Bearer " + token}, trust_env=False) as http:
        assert (await http.get(url, headers={"Authorization": "Bearer " + wrong_token})).status_code == 403
        async with streamable_http_client(url, http_client=http) as (r, w, _), ClientSession(r, w) as client:
            await client.initialize()
            tools = await client.list_tools()
            names = {t.name for t in tools.tools}
            if role == "research":
                assert names == {"flight_status", "search_alternatives"}
                forbidden = await client.call_tool("book_option", {"case_id": "C1", "option": "train-1840"})
                assert forbidden.isError
                status = await client.call_tool("flight_status", {"flight": "FG101"})
                assert status.structuredContent["status"] == "cancelled"
                results = await client.call_tool("search_alternatives", {"flight": "FG101"})
                assert {o["fare_gbp"] for o in results.structuredContent["offers"]} == {145, 385}
                return
            assert names == {"book_option"}
            receipt = await client.call_tool("book_option", {"case_id": "C1", "option": "train-1840"})
            assert receipt.structuredContent["reference"] == "DEMO-C1"
            conflict = await client.call_tool("book_option", {"case_id": "C1", "option": "flight-1930"})
            assert conflict.isError
            if restart:
                lost = await client.call_tool("book_option", {"case_id":"C2","option":"train-1840"})
                assert lost.isError and "option no longer available" in lost.content[0].text
                other = await client.call_tool("book_option", {"case_id":"C2","option":"flight-1930"})
                assert other.structuredContent["reference"] == "DEMO-C2"


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--signed-client", action="store_true", help="also use the qualified host and outbound WASI profile")
args = parser.parse_args()
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    tokens = {role: secrets.token_urlsafe(32) for role in ("research", "booking")}
    for role, other in (("research", "booking"), ("booking", "research")):
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        config = work / (role + ".json")

        for attempt in range(2 if role == "booking" else 1):
            config.write_text(json.dumps({"port":port,"bearer":tokens[role],"role":role,
                "unavailable_at_booking":["train-1840"] if attempt else []}))
            with peer(config, port):
                asyncio.run(asyncio.wait_for(call(port, tokens[role], tokens[other], role, attempt), timeout=30))
                if args.signed_client:
                    from signed_client import exercise
                    exercise(work / f"{role}-{attempt}", port, tokens[role], role)
        if role == "research":
            assert not (work / "bookings.sqlite").exists()
    with sqlite3.connect(work / "bookings.sqlite") as db:
        cases = db.execute("SELECT case_id, option FROM bookings ORDER BY case_id").fetchall()
    expected = [("C1", "train-1840"),("C2","flight-1930")]
    if args.signed_client:
        expected.append(("SIGNED1", "flight-1930"))
    assert cases == expected, cases
print("Passed separate research and booking credentials, denied booking, replay and independent effect count")
