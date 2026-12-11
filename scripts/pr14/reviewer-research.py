"""Embedded clients for a case initiator and a separate reviewer against the signed case application."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import hmac
import json
import os
from pathlib import Path
import runpy
import secrets
import sqlite3
import subprocess
import sys
import threading

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr09"))
import durable_review
import with_model

durable_review.host = root / "target/pr-11/runtime/fastgentic-host"
invoke = runpy.run_path(str(root / "scripts/pr14/invoke_fixture.py"))["invoke"]


def exercise(work, durable, versions):
    tokens = {actor: secrets.token_urlsafe(24) for actor in ("engine", "reviewer")}
    allowed = {
        "conveyancing.review": ["review", "conveyancing.review@1"],
        "conveyancing.research": ["research", "conveyancing.research@1"],
    }

    def query(actor, path, raw):
        if path == "/workforce/review" and actor == "reviewer":
            return invoke(
                durable_review.host,
                work / "direct.json",
                actor,
                {"claim": ["workforce", "workforce.claim@1"]},
                "/invoke/claim",
                raw,
            )
        return invoke(durable_review.host, durable, actor, allowed, path, raw)

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            authority = f"127.0.0.1:{self.server.server_port}"
            if (
                self.headers.get("Host") != authority
                or self.headers.get("Origin", "http://" + authority)
                != "http://" + authority
            ):
                return self.send_error(403)
            actor = next(
                (
                    name
                    for name, token in tokens.items()
                    if hmac.compare_digest(
                        "Bearer " + token, self.headers.get("Authorization", "")
                    )
                ),
                None,
            )
            if not actor:
                return self.send_error(401)
            self.connection.settimeout(5)
            try:
                size = int(self.headers["Content-Length"])
                if (
                    not 0 < size <= 8192
                    or self.headers.get_content_type() != "application/json"
                ):
                    return self.send_error(400)
                raw = self.rfile.read(size)
                if len(raw) != size:
                    return self.send_error(400)
                code, result = query(actor, self.path, raw)
                data = json.dumps(result).encode()
                self.send_response(code)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
            except (ValueError, TypeError, TimeoutError, subprocess.TimeoutExpired):
                self.send_error(400)

    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            subprocess.run(
                ["node", root / "sdk/tests/reviewer-research.mjs"],
                env={
                    **os.environ,
                    "FG_URL": f"http://127.0.0.1:{server.server_port}",
                    "FG_SESSIONS": json.dumps(tokens),
                    "FG_ORIGINAL": versions["original"],
                },
                check=True,
                timeout=400,
            )
        finally:
            server.shutdown()
            thread.join()
    with sqlite3.connect(work / "state/executions.sqlite") as db:
        rows = dict(
            db.execute(
                "SELECT json_extract(record,'$.route'),json_extract(record,'$.actor') FROM executions WHERE parent IS NULL"
            )
        )
        assert rows["review"] == "engine" and rows["research"] == "reviewer", rows
        print(
            "Independent execution rows confirm case ownership by engine and research ownership by reviewer."
        )


with_model.main(lambda work: durable_review.exercise(work, on_deployment=exercise))
