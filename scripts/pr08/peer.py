"""Bounded local MCP peer for outbound interoperability testing."""
import json
import secrets
import sys
from pathlib import Path

import uvicorn
from mcp.server.fastmcp import FastMCP
from starlette.responses import Response

settings = json.loads(Path(sys.argv[1]).read_bytes())
server = FastMCP("PR-08 local peer", host="127.0.0.1", port=settings["port"])


@server.tool()
def echo(value: bool) -> dict:
    return {"value": value}


service = server.streamable_http_app()


async def authenticated(scope, receive, send):
    if scope["type"] == "http":
        token = dict(scope["headers"]).get(b"authorization", b"")
        if not secrets.compare_digest(token, ("Bearer " + settings["token"]).encode()):
            await Response(status_code=401)(scope, receive, send)
            return
    await service(scope, receive, send)


uvicorn.run(authenticated, host="127.0.0.1", port=settings["port"], access_log=False)
