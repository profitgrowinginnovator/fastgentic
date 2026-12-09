"""Operator-only recovery for the synthetic Amsterdam supplier. Never called by the browser."""
import asyncio
import hashlib
import json
from pathlib import Path
import sys

import httpx
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client
from server import TravelSite


def canonical(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True)


def digest(target, contract, value):
    return hashlib.sha256(
        canonical([target, contract, list(canonical(value).encode())]).encode()
    ).hexdigest()


async def lookup(site, case_id):
    cfg = json.loads((site.work / "booking.json").read_bytes())
    async with httpx.AsyncClient(
        headers={"Authorization": "Bearer " + cfg["bearer"]}, trust_env=False, timeout=8
    ) as http:
        async with streamable_http_client(
            f"http://127.0.0.1:{cfg['port']}/mcp", http_client=http
        ) as (r, w, _):
            async with ClientSession(r, w) as client:
                await client.initialize()
                result = await client.call_tool("lookup_booking", {"case_id": case_id})
                if result.isError:
                    raise ValueError(
                        "Supplier has no confirmed reservation. Keep the case paused."
                    )
                return result


def recover(site):
    saved = json.loads((site.work / "browser-case.json").read_bytes())
    case_id, task = saved["case"], saved["task"]
    snap = site.snapshot(task)
    if snap["status"] != "waiting" or snap["subscription"] != "effects":
        raise ValueError("Expected a case paused for unknown effects.")
    record = site.case(case_id)
    if record["status"] != "approved" or record["choice"] not in (
        "train-1840",
        "flight-1930",
    ):
        raise ValueError("The case no longer authorizes this booking.")
    evidence = asyncio.run(asyncio.wait_for(lookup(site, case_id), 30))
    booking = evidence.structuredContent
    if booking != {
        "case_id": case_id,
        "option": record["choice"],
        "reference": "DEMO-" + case_id,
    }:
        raise ValueError("Supplier reservation does not match the approved case.")

    def store(op, **arguments):
        response = site.call(
            "run",
            site.work / "reconciler.json",
            "reconciler",
            "state",
            "local.execution-store@1",
            site.payload(dict(op=op, id=task, **arguments)),
        )
        return response["value"]

    pending = store("pending_effects")
    inner_input = {
        "method": "tools/call",
        "params": {
            "name": "book_option",
            "arguments": {"case_id": case_id, "option": record["choice"]},
        },
    }
    contract = {
        "reserve": ("travel.reserve@1", {"case_id": case_id}),
        "booking_supplier": ("local.mcp-client@1", inner_input),
    }
    targets = [p["target"] for p in pending]
    if (
        not targets
        or len(set(targets)) != len(targets)
        or any(t not in contract for t in targets)
    ):
        raise ValueError("Unrecognized pending effects. Leave the case paused.")
    for p in pending:
        if p["state"] != "unknown" or p["input_digest"] != digest(
            p["target"], *contract[p["target"]]
        ):
            raise ValueError("Effect input differs from the approved booking.")
    # Both tools return the same typed Reservation; encode its original protocol envelope.
    results = {
        "booking_supplier": evidence.model_dump(
            by_alias=True, exclude_none=True, mode="json"
        ),
        "reserve": {"booking_status": "booked", "reference": booking["reference"]},
    }
    for p in sorted(pending, key=lambda x: x["target"] == "reserve"):
        store(
            "reconcile",
            effect_id=p["effect_id"],
            input_digest=p["input_digest"],
            result_json=canonical(
                {"completed": list(canonical(results[p["target"]]).encode())}
            ),
            attestation="supplier-" + booking["reference"],
        )
    if store("pending_effects"):
        raise RuntimeError("Reconciliation left unresolved entries.")
    return booking


if __name__ == "__main__":
    site = TravelSite(Path(sys.argv[1]).resolve(), 49315, showcase=True)
    print(canonical(recover(site)))
