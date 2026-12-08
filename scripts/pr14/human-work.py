"""Loopback workforce adapter qualification with distinct synthetic reviewer sessions."""
import base64
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import sqlite3
import subprocess
import tempfile
import threading

root = Path(__file__).resolve().parents[2]
claim = runpy.run_path(str(root / "scripts/pr09/signed_claim.py"))
host = root / "target/pr-11/runtime/fastgentic-host"
tokens = {actor: secrets.token_urlsafe(32) for actor in ("reviewer", "other", "editor")}

with tempfile.TemporaryDirectory() as tmp:
    workspace = Path(tmp)
    editor = workspace / "editor"
    case = editor / "case"
    case.mkdir(parents=True)
    proof = root / "docs/evidence/pr-09/editor"
    for filename in ("original.docx", "editor.json"):
        shutil.copyfile(proof / filename, case / filename)
    release, versions = claim["prepare"](
        workspace, root / "target/pr-14/workforce-infrastructure.wasm", editor
    )
    with sqlite3.connect(workspace / "data/workforce.db") as db:
        db.execute("DELETE FROM document_version")
    config = release / "deployment.json"
    deployment = json.loads(config.read_bytes())
    deployment["resource_policy"] = json.loads(
        (root / "examples/infrastructure/resource-policy.json").read_bytes()
    )
    config.write_text(json.dumps(deployment))

    def signed(actor, payload):
        with tempfile.NamedTemporaryFile(dir=workspace) as request:
            request.write(json.dumps(payload).encode())
            request.flush()
            result = subprocess.run(
                [
                    host,
                    "run",
                    config,
                    actor,
                    "workforce",
                    claim["contract"],
                    request.name,
                ],
                capture_output=True,
                timeout=90,
            )
        if result.returncode:
            raise PermissionError("workforce rejected operation")
        return json.loads(result.stdout)

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            authority = f"127.0.0.1:{self.server.server_port}"
            if (
                self.path
                not in ("/workforce/review", "/workforce/document", "/workforce/import")
                or self.headers.get("Host") != authority
                or self.headers.get("Origin", "http://" + authority)
                != "http://" + authority
            ):
                return self.send_error(403)
            actor = next(
                (
                    a
                    for a, t in tokens.items()
                    if hmac.compare_digest(
                        self.headers.get("Authorization", ""), "Bearer " + t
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
                    not 0 < size <= 65536
                    or self.headers.get_content_type() != "application/json"
                ):
                    return self.send_error(400)
                body = self.rfile.read(size)
                if len(body) != size:
                    return self.send_error(400)
                payload = json.loads(body)
                if self.path == "/workforce/document":
                    if set(payload) != {"task", "revision", "original"}:
                        return self.send_error(400)
                    current = signed(actor, {**payload, "action": {"op": "open"}})
                    raw = (case / "original.docx").read_bytes()
                    digest = hashlib.sha256(raw).hexdigest()
                    if current["original"] != digest:
                        return self.send_error(409)
                    value = {"digest": digest, "base64": base64.b64encode(raw).decode()}
                elif self.path == "/workforce/import":
                    if actor != "editor" or set(payload) != {"task", "base64"}:
                        return self.send_error(403)
                    raw = base64.b64decode(payload["base64"], validate=True)
                    if hashlib.sha256(raw).hexdigest() != versions["reviewed"]:
                        return self.send_error(409)
                    with tempfile.NamedTemporaryFile(dir=case, delete=False) as stage:
                        stage.write(raw)
                    Path(stage.name).replace(case / "reviewed.docx")
                    value = signed(
                        actor,
                        {
                            "op": "import_review",
                            "task": payload["task"],
                            "case_id": "case",
                        },
                    )
                else:
                    value = signed(actor, payload)
                data = json.dumps(value).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
            except PermissionError:
                return self.send_error(422)
            except (OSError, ValueError, TypeError, subprocess.TimeoutExpired):
                self.send_error(400)

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            subprocess.run(
                ["node", root / "sdk/tests/workforce.mjs"],
                env={
                    **os.environ,
                    "FG_URL": f"http://127.0.0.1:{server.server_port}",
                    "FG_SESSIONS": json.dumps(tokens),
                    "FG_VERSIONS": json.dumps(versions),
                    "FG_DOCS": str(proof),
                },
                check=True,
                timeout=180,
            )
        finally:
            server.shutdown()
            thread.join()
    with sqlite3.connect(workspace / "data/workforce.db") as db:
        row = db.execute(
            "SELECT phase,reviewer,reviewed FROM review WHERE tenant='fixture' AND task='task'"
        ).fetchone()
        assert db.execute("SELECT count(*) FROM review_receipt").fetchone() == (1,)
        assert db.execute(
            "SELECT count(*) FROM review_history WHERE action='submit'"
        ).fetchone() == (1,)
        assert row == ("submitted", "reviewer", versions["reviewed"]), row
    print(
        "Independent database read verified the reviewer and exact submitted document digest."
    )
