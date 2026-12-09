"""Single-visitor development console for the signed local fixture."""
import asyncio
import fcntl
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import mimetypes
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import sys

assets = Path(__file__).resolve().parent
root = assets.parents[2]
sys.path.insert(0, str(root / "scripts/pr15"))
from journey import dependencies
from task_lookup import pb, request
from travel_site import TravelSite


def verified_input(effect, record, digest):
    # Only synthetic requests whose complete input matches the durable journal may be displayed.
    target = effect["target"]
    method = effect["id"].rsplit(":", 1)[-1]
    if target == "policies":
        contract = "travel.policies@1"
        candidates = [
            {
                "op": "search",
                "query": "replacement fare rail manager approval threshold",
            }
        ]
    elif target in ("research_supplier", "booking_supplier"):
        contract = "local.mcp-client@1"
        if method in ("search_alternatives", "flight_status"):
            inputs = [{"flight": record["original_flight"]}]
        elif method == "book_option":
            inputs = [
                {"case_id": record["case_id"], "option": o["option"]}
                for o in record["offers"]
            ]
        else:
            return None
        candidates = [
            {"method": "tools/call", "params": {"name": method, "arguments": args}}
            for args in inputs
        ]
    else:
        return None

    def encode(v):
        return json.dumps(
            v, sort_keys=True, separators=(",", ":"), ensure_ascii=False
        ).encode()

    for value in candidates:
        if (
            hashlib.sha256(encode([target, contract, list(encode(value))])).hexdigest()
            == digest
        ):
            return value
    return None


class Console:
    def __init__(self, site):
        self.site = site
        self.bookmark = site.work / "browser-case.json"
        deployment = json.loads(site.run_config.read_bytes())
        signed = deployment["routes"]["itinerary"]
        component = Path(signed["component"])
        self.digest = hashlib.sha256(component.read_bytes()).hexdigest()
        # Export from the session's signed WASM even if the checkout was rebuilt.
        with tempfile.TemporaryDirectory(dir=site.work) as tmp:
            project = Path(tmp)
            (project / ".fastgentic").mkdir()
            (project / ".fastgentic/trust.json").write_text(
                json.dumps(deployment["trust_roots"])
            )
            shutil.copyfile(component, project / "application.wasm")
            shutil.copyfile(signed["release"], project / "application.release.json")
            subprocess.run(
                ["fastgentic", "export", "application.wasm", "-o", "definition.json"],
                cwd=project,
                check=True,
                timeout=60,
                stdout=subprocess.DEVNULL,
            )
            self.definition = json.loads((project / "definition.json").read_bytes())[
                "capabilities"
            ]["itinerary"]["config"]

    def start(self, body):
        if self.bookmark.exists():
            previous = json.loads(self.bookmark.read_bytes())
            if self.site.snapshot(previous["task"])["status"] != "completed":
                raise ValueError("Finish the open case before starting another.")
        message = body.get("message")
        if not isinstance(message, str) or not 1 <= len(message.encode()) <= 500:
            raise ValueError("Enter a traveller request of 1 to 500 UTF-8 bytes.")
        case = ("SOLD" if body.get("preset") == "sold" else "TR") + secrets.token_hex(6)
        response = asyncio.run(
            request(
                self.site,
                self.site.port,
                self.site.run_config,
                lambda c: c.send_message(
                    pb.SendMessageRequest(
                        configuration=pb.SendMessageConfiguration(
                            return_immediately=True
                        ),
                        message=pb.Message(
                            message_id=case,
                            role=pb.ROLE_USER,
                            parts=[pb.Part(text=message)],
                        ),
                    )
                ),
            )
        )
        receipt = {"case": case, "task": response.task.id}
        staged = self.bookmark.with_suffix(".tmp")
        staged.write_text(json.dumps(receipt))
        staged.replace(self.bookmark)
        return self.read()

    def revision(self):
        if not self.bookmark.exists():
            return {"task": None}
        task = json.loads(self.bookmark.read_bytes())["task"]
        return {"task": task, "revision": self.site.snapshot(task)["revision"]}

    def read(self):
        if not self.bookmark.exists():
            return {"case": None}
        saved = json.loads(self.bookmark.read_bytes())
        task = saved["task"]
        snapshot = self.site.snapshot(task)
        for _ in range(24):
            if snapshot["status"] != "runnable":
                break
            snapshot = self.site.call("resume", self.site.run_config, "api", task)
        else:
            raise RuntimeError("The worker exceeded its transition budget")
        external = asyncio.run(
            request(
                self.site,
                self.site.port,
                self.site.read_config,
                lambda c: c.get_task(pb.GetTaskRequest(id=task)),
            )
        )
        events = []
        cursor = None
        for _ in range(64):
            query = {"op": "observe", "execution": task}
            if cursor:
                query["after"] = cursor
            page = self.site.call(
                "run",
                self.site.history_config,
                "api",
                "history",
                "local.execution-history@1",
                self.site.payload(query),
            )
            if page["reset"]:
                raise RuntimeError(
                    "History changed during inspection. Refresh the case."
                )
            events.extend(page["events"])
            if not page["more"]:
                break
            cursor = page["cursor"]
        else:
            raise RuntimeError("History exceeded the local inspection budget")
        effects = []
        for _ in range(16):
            query = {"op": "inspect_effects", "execution": task}
            if effects:
                query["after"] = effects[-1]["id"]
            page = self.site.call(
                "run",
                self.site.history_config,
                "api",
                "history",
                "local.execution-history@1",
                self.site.payload(query),
            )
            if page["revision"] != snapshot["revision"]:
                raise RuntimeError("Execution changed during inspection")
            effects.extend(page["effects"])
            if not page["more"]:
                break
        else:
            raise RuntimeError("Effect inspection exceeded the local budget")
        record = self.site.case(saved["case"])
        for key in ("offers", "policy", "history"):
            record[key] = json.loads(record[key])
        for effect in effects:
            digest = effect.pop("input_digest", None)
            if digest:
                candidate = verified_input(effect, record, digest)
                if candidate is not None:
                    effect["input"] = candidate
        return {
            "case": record,
            "task": task,
            "protocol": pb.TaskState.Name(external.status.state),
            "execution": {
                k: snapshot[k] for k in ("status", "subscription", "revision")
            },
            "effects": effects,
            "events": events,
            "definition": self.definition,
            "digest": self.digest,
        }

    def deliver(self, body):
        saved = json.loads(self.bookmark.read_bytes())
        role = body.get("role")
        if (
            role not in ("manager", "traveller", "specialist")
            or type(body.get("revision")) is not int
        ):
            raise ValueError("Choose a synthetic identity and refresh the task.")
        if body.get("task") != saved["task"] or body.get("subscription") not in (
            "manager_decision",
            "traveller_decision",
            "specialist_decision",
            "replacement_decision",
        ):
            raise ValueError("This task is no longer available.")
        step = next(
            s
            for s in self.definition["steps"]
            if s.get("subscription") == body["subscription"]
        )
        if body.get("choice") not in step["choices"]:
            raise ValueError(
                "This response is outside the choices allowed by the signed definition."
            )
        result = self.site.call(
            "deliver",
            self.site.run_config,
            role,
            saved["task"],
            str(body["revision"]),
            body["subscription"],
            f"{saved['task']}-web-{body['revision']}-{role}",
            self.site.payload({"choice": body.get("choice")}),
        )
        if result["status"] in ("failed", "cancelled"):
            raise ValueError("The worker rejected the action.")
        return self.read()


class Handler(BaseHTTPRequestHandler):
    def setup(self):
        super().setup()
        self.connection.settimeout(10)

    def reply(self, status, body, typ="application/json"):
        if typ == "application/json":
            body = json.dumps(body).encode()
        self.send_response(status)
        for header, value in {
            "Content-Type": typ,
            "Content-Length": str(len(body)),
            "Cache-Control": "no-store",
            "Content-Security-Policy": "default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
            "X-Content-Type-Options": "nosniff",
        }.items():
            self.send_header(header, value)
        self.end_headers()
        self.wfile.write(body)

    def valid(self):
        return self.headers.get("Host") == self.server.address

    def do_GET(self):
        if not self.valid() or (
            self.path.startswith("/api/")
            and self.headers.get("Sec-Fetch-Site") == "cross-site"
        ):
            return self.reply(403, {})
        files = {"/": "index.html", "/app.js": "app.js", "/centre.css": "centre.css"}
        if self.path in files:
            name = files[self.path]
            return self.reply(
                200, (assets / name).read_bytes(), mimetypes.guess_type(name)[0]
            )
        if self.path == "/api/revision":
            return self.operation(console.revision)
        if self.path == "/api/case":
            return self.operation(console.read)
        self.reply(404, {})

    def do_POST(self):
        if (
            not self.valid()
            or self.headers.get("Origin") != "http://" + self.server.address
        ):
            return self.reply(403, {})
        try:
            length = int(self.headers.get("Content-Length", -1))
            if (
                not 0 < length <= 2048
                or self.headers.get_content_type() != "application/json"
            ):
                raise ValueError()
            body = json.loads(self.rfile.read(length))
            if not isinstance(body, dict):
                raise ValueError()
        except ValueError:
            return self.reply(400, {"error": "Expected a small JSON object."})
        if self.path == "/api/open":
            return self.operation(lambda: console.start(body))
        if self.path == "/api/respond" and console.bookmark.exists():
            return self.operation(lambda: console.deliver(body))
        self.reply(404, {})

    def operation(self, action):
        try:
            value = action()
        except ValueError as err:
            return self.reply(409, {"error": str(err)})
        except Exception as err:
            print(type(err).__name__, file=sys.stderr, flush=True)
            return self.reply(
                409,
                {
                    "error": "The worker could not complete this request. Check your role and refresh the case before retrying."
                },
            )
        self.reply(200, value)


if __name__ == "__main__":
    os.umask(0o077)
    work = (
        Path(sys.argv[1]).resolve()
        if len(sys.argv) == 2
        else root / "target/pr-16/session"
    )
    work.mkdir(mode=0o700, parents=True, exist_ok=True)
    with (work / "centre.lock").open("a") as lock, HTTPServer(
        ("127.0.0.1", 49316), Handler
    ) as server:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        server.address = "127.0.0.1:49316"
        console = Console(TravelSite(work, 49315, showcase=True))
        with dependencies(console.site):
            print("Travel Operations Centre   http://" + server.address, flush=True)
            server.serve_forever()
