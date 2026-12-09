"""Synthetic travel supplier served over authenticated MCP Streamable HTTP."""
import hmac
import json
from pathlib import Path
import sqlite3
import sys
import time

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
unavailable = settings.get("unavailable_at_booking", [])
if not isinstance(unavailable, list) or any(option not in offers for option in unavailable):
    raise ValueError("unavailable_at_booking must contain known option IDs")
role = settings["role"]
if role not in {"research", "booking"}:
    raise ValueError("expected a research or booking supplier role")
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
    departure: str
    currency: str = "GBP"


class Search(BaseModel):
    offers: list[Offer]


class Reservation(BaseModel):
    case_id: str
    option: str
    reference: str


def flight_status(flight: str) -> Flight:
    """Return the status of the original synthetic flight."""
    if flight not in ("FG101", "FG216"):
        raise ValueError("unknown original flight")
    return Flight(flight=flight, origin="Amsterdam" if flight == "FG216" else "Edinburgh", destination="London", status="cancelled")


def search_alternatives(flight: str) -> Search:
    """Return the two available replacement journeys."""
    flight_status(flight)
    return Search(offers=[Offer(option=name, departure="18:40" if name == "train-1840" else "19:30", **offer) for name, offer in offers.items()])


def book_option(case_id: str, option: str) -> Reservation:
    """Simulate a single reservation per case, rejecting conflicting retries."""
    if not 1 <= len(case_id) <= 40 or not case_id.isascii() or not case_id.isalnum() or option not in offers:
        raise ValueError("invalid case or option")
    with sqlite3.connect(db_path, timeout=5) as db:
        db.execute("BEGIN IMMEDIATE")
        existing = db.execute("SELECT option FROM bookings WHERE case_id=?", (case_id,)).fetchone()
        if existing is None:
            if option in unavailable or (settings.get("simulate_sold_out") and case_id.startswith("SOLD") and option == "flight-1930"):
                raise ValueError("option no longer available")
            db.execute("INSERT INTO bookings(case_id, option) VALUES (?,?)", (case_id, option))
        elif existing[0] != option:
            raise ValueError("case already booked with a different option")
    if existing is None and settings.get("crash_probe") and case_id.startswith("CRASH"):
        # The qualification driver kills the worker after this external commit.
        time.sleep(20)
    return Reservation(case_id=case_id, option=option, reference="DEMO-" + case_id)


if role == "booking":
    with sqlite3.connect(db_path) as db:
        db.execute("CREATE TABLE IF NOT EXISTS bookings(case_id TEXT PRIMARY KEY, option TEXT NOT NULL)")
    server.tool()(book_option)
    if settings.get("simulate_sold_out"):
        @server.tool()
        def lookup_booking(case_id: str) -> Reservation:
            """Read an existing reservation for reconciliation without creating one."""
            with sqlite3.connect(db_path) as db:
                row = db.execute("SELECT option FROM bookings WHERE case_id=?", (case_id,)).fetchone()
            if row is None:
                raise ValueError("no booking for case")
            return Reservation(case_id=case_id, option=row[0], reference="DEMO-" + case_id)
else:
    server.tool()(flight_status)
    server.tool()(search_alternatives)

app = server.streamable_http_app()


async def authenticated(scope, receive, send):
    if scope["type"] == "http" and not hmac.compare_digest(
        dict(scope["headers"]).get(b"authorization", b""), ("Bearer " + token).encode()
    ):
        await Response(status_code=403)(scope, receive, send)
        return
    await app(scope, receive, send)


uvicorn.run(authenticated, host="127.0.0.1", port=settings["port"], access_log=False)
