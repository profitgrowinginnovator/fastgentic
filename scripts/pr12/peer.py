"""Read-only synthetic maintenance calendar served by the upstream MCP SDK."""
import json
import secrets
import sys
from pathlib import Path
import uvicorn
from pydantic import BaseModel
from mcp.server.fastmcp import FastMCP
from starlette.responses import Response

config = json.loads(Path(sys.argv[1]).read_bytes())
server = FastMCP("maintenance-calendar")


class Window(BaseModel):
    node: str
    scheduled: bool


@server.tool()
def maintenance_window(node: str) -> Window:
    """Look up a registered device's maintenance window."""
    if node != "edge-a":
        raise ValueError("unknown device")
    return Window(node=node, scheduled=False)


service = server.streamable_http_app()


async def authenticated(scope, receive, send):
    if scope["type"] == "http" and not secrets.compare_digest(
        dict(scope["headers"]).get(b"authorization", b""),
        ("Bearer " + config["bearer"]).encode(),
    ):
        await Response(status_code=403)(scope, receive, send)
        return
    await service(scope, receive, send)


uvicorn.run(
    authenticated,
    host="127.0.0.1",
    port=int(config["address"].split(":")[1]),
    access_log=False,
)
