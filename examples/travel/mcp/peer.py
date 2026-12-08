"""Synthetic travel supplier served over authenticated MCP Streamable HTTP."""
import hmac
import json
from pathlib import Path
import sqlite3
import sys

from mcp.server.fastmcp import FastMCP
from pydantic import BaseModel
from starlette.responses import Response
import uvicorn

settings = json.loads(Path(sys.argv[1]).read_bytes())
token = settings["bearer"]
if len(token) < 32:
    raise ValueError("supply a fresh local bearer token of at least 32 characters")
db_path = Path(sys.argv[1]).resolve().with_name("bookings.sqlite")
offers = {
    "train-1840": {"mode": "train", "arrival": "21:05", "fare_gbp": 145},
    "flight-1930": {"mode": "flight", "arrival": "20:50", "fare_gbp": 385},
}
with sqlite3.connect(db_path) as db:
    db.execute("CREATE TABLE IF NOT EXISTS bookings(case_id TEXT PRIMARY KEY, option TEXT NOT NULL)")
server = FastMCP("synthetic-travel")


class Flight(BaseModel):
    flight: str
    origin: str
    destination: str
    status: str


class Offer(BaseModel):
    option: str
    mode: str
    arrival: str
    fare_gbp: int


class Search(BaseModel):
    offers: list[Offer]


class Reservation(BaseModel):
    case_id: str
    option: str
    reference: str


@server.tool()
def flight_status(flight: str) -> Flight:
    """Return the status of the original synthetic flight."""
    if flight != "FG101":
        raise ValueError("unknown original flight")
    return Flight(flight=flight, origin="Edinburgh", destination="London", status="cancelled")


@server.tool()
def search_alternatives(flight: str) -> Search:
    """Return the two available replacement journeys."""
    flight_status(flight)
    return Search(offers=[Offer(option=name, **offer) for name, offer in offers.items()])


@server.tool()
def book_option(case_id: str, option: str) -> Reservation:
    """Simulate a single reservation per case, rejecting conflicting retries."""
    if not 1 <= len(case_id) <= 40 or not case_id.isascii() or not case_id.isalnum() or option not in offers:
        raise ValueError("invalid case or option")
    with sqlite3.connect(db_path, timeout=5) as db:
        db.execute("INSERT INTO bookings VALUES (?,?) ON CONFLICT(case_id) DO NOTHING", (case_id, option))
        chosen, = db.execute("SELECT option FROM bookings WHERE case_id=?", (case_id,)).fetchone()
        if chosen != option:
            raise ValueError("case already booked with a different option")
    return Reservation(case_id=case_id, option=option, reference="DEMO-" + case_id)


app = server.streamable_http_app()


async def authenticated(scope, receive, send):
    if scope["type"] == "http" and not hmac.compare_digest(
        dict(scope["headers"]).get(b"authorization", b""), ("Bearer " + token).encode()
    ):
        await Response(status_code=403)(scope, receive, send)
        return
    await app(scope, receive, send)


uvicorn.run(authenticated, host="127.0.0.1", port=settings["port"], access_log=False)
