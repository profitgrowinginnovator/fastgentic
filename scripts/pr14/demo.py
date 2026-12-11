"""Serve the web example and forward authenticated requests to the signed PR-12 WASI adapter."""
import argparse
import contextlib
import hmac
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
import json
import re
import secrets
import runpy
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import threading
import time

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts/pr12"))
from fixture import Site


def cancel(host, deployment, raw):
    command = json.loads(raw)
    if not isinstance(command, dict) or set(command) != {"execution", "revision"}:
        raise ValueError("invalid cancellation")
    execution, revision = command["execution"], command["revision"]
    if (
        not isinstance(execution, str)
        or not re.fullmatch(r"[A-Za-z0-9_-]{1,160}", execution)
        or type(revision) is not int
        or not 0 <= revision <= 2**53 - 1
    ):
        raise ValueError("invalid cancellation")
    result = subprocess.run(
        [host, "cancel", deployment, "noc", execution, str(revision)],
        capture_output=True,
        timeout=90,
    )
    if result.returncode:
        status = (
            409
            if result.stderr.splitlines()[-1:] == [b"cancel failed Conflict"]
            else 422
        )
        return status, {"error": "cancellation rejected"}
    record = json.loads(result.stdout)
    record.update(output_json=None, subscription=None, failure=None)
    return 200, record


def negotiate(raw):
    request = json.loads(raw)
    if not isinstance(request, dict) or set(request) != {"protocol", "components"}:
        raise ValueError("invalid session")
    components = request["components"]
    if (
        not isinstance(components, list)
        or len(components) > 64
        or not all(
            isinstance(c, str)
            and re.fullmatch(r"[A-Z][A-Za-z0-9]{0,63}@[1-9][0-9]{0,5}", c)
            for c in components
        )
    ):
        raise ValueError("invalid catalogue")
    if type(request["protocol"]) is int and request["protocol"] == 1:
        for version in (2, 1):
            key = f"NetworkTopology@{version}"
            if key in components:
                return 200, {"protocol": 1, "components": [key]}
    return 426, {"error": "upgrade required"}


def observe(site, config, actor, raw, path):
    page = path == "/history"
    sharing = path == "/share-reference"
    command = json.loads(raw)
    if not isinstance(command, dict) or set(command) != (
        {"execution", "after"} if page else {"execution"}
    ):
        raise ValueError("invalid observation")
    execution = command["execution"]
    after = command.get("after")
    if (
        not isinstance(execution, str)
        or not re.fullmatch(r"[A-Za-z0-9_-]{1,160}", execution)
        or (after is not None and (not isinstance(after, str) or len(after) > 256))
    ):
        raise ValueError("invalid cursor or execution ID")
    with tempfile.NamedTemporaryFile(dir=site.work) as request:
        request.write(
            json.dumps(
                {
                    "op": "share_reference" if sharing else "observe",
                    "execution": execution,
                    "after": after,
                }
            ).encode()
        )
        request.flush()
        outcome = subprocess.run(
            [
                site.host,
                "run",
                config,
                actor,
                "history",
                "local.execution-history@1",
                request.name,
            ],
            capture_output=True,
            timeout=90,
        )
    if outcome.returncode:
        if b'"code":"denied"' in outcome.stderr:
            return 404, {}
        return 503, {"error": "history unavailable"}
    result = json.loads(outcome.stdout)
    return 200, result if page or sharing else result["snapshot"]


class LocalAccessTokens:
    """Short-lived opaque tokens for the fixture's single authenticated noc operator."""
    def __init__(self):
        self._tokens = {}
        self._lock = threading.Lock()

    def issue(self):
        now = time.monotonic()
        with self._lock:
            self._tokens = {key: end for key, end in self._tokens.items() if end > now}
            if len(self._tokens) >= 64:
                return 429, {"error": "too many active sessions"}
            token = secrets.token_urlsafe(32)
            self._tokens[token] = now + 20
            return 200, {"access_token": token, "expires_in": 20}

    def valid(self, authorization):
        if not authorization.startswith("Bearer "):
            return False
        with self._lock:
            return self._tokens.get(authorization[7:], 0) > time.monotonic()


def serve(port, token_path, web_assets=None, state_dir=None):
    if state_dir:
        state_dir.mkdir(mode=0o700, parents=True, exist_ok=True)
        if any(
            entry.name not in ("executions.sqlite", "executions.sqlite-journal")
            for entry in state_dir.iterdir()
        ):
            raise ValueError("select a dedicated fixture execution-state directory")
    with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
        work = Path(tmp)
        # Pick the guest port before signing its listen grant.
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            guest_port = sock.getsockname()[1]
        site = Site(
            work,
            [guest_port],
            root / "target/pr-14/embedded-infrastructure.wasm",
            state_dir,
        )
        onboarding = site.sign(
            "onboarding",
            root / "target/pr-14/onboarding/application.wasm",
            {
                "start": {
                    "capability": "start",
                    "contract": "onboarding.start@1",
                    "max_grants": [],
                }
            },
            False,
        )
        site.deploy["routes"].update(onboarding["routes"])
        config = site.config("adapter", ["ag-ui", "topology", "sql"], durable=True)
        request = site.payload({"listen": f"127.0.0.1:{guest_port}"})
        gate = threading.Lock()
        access = LocalAccessTokens()
        invoke = runpy.run_path(str(root / "scripts/pr14/invoke_fixture.py"))["invoke"]
        public_routes = {
            "onboarding.start": ["start", "onboarding.start@1"],
            "dispatch.lookup": ["lookup", "dispatch.lookup@1"],
            "network.topology": ["topology", "network.topology@1"],
        }
        rest_config = site.config(
            "workspace", ["lookup", "topology", "sql", "start"], durable=True
        )

        observation_config = site.config("observation", ["history"])

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_GET(self):
                assets = {
                    "/": (
                        (web_assets or root / "examples/embedded-react") / "index.html",
                        "text/html",
                    ),
                    "/app.js": (
                        (web_assets or root / "target/pr-14") / "app.js",
                        "text/javascript",
                    ),
                }
                if (
                    self.headers.get("Host") != self.server.authority
                    or self.path not in assets
                ):
                    return self.send_error(404)
                path, mime = assets[self.path]
                data = path.read_bytes()
                self.send_response(200)
                self.send_header("Content-Type", mime)
                self.send_header("Content-Length", str(len(data)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(data)

            def do_POST(self):
                origin = "http://" + self.server.authority
                if (
                    self.path
                    not in (
                        "/agent",
                        "/local-access-token",
                        "/resume",
                        "/cancel",
                        "/snapshot",
                        "/share-reference",
                        "/history",
                        "/session",
                        "/discover",
                        *("/invoke/" + alias for alias in public_routes),
                    )
                    or self.headers.get("Host") != self.server.authority
                    or self.headers.get("Origin", origin) != origin
                ):
                    return self.send_error(403)
                authorization = self.headers.get("Authorization", "")
                operator = hmac.compare_digest(authorization.encode(), ("Bearer " + site.token).encode())
                if not operator and (self.path == "/local-access-token" or not access.valid(authorization)):
                    return self.send_error(401)
                try:
                    length = int(self.headers["Content-Length"])
                except (TypeError, ValueError):
                    return self.send_error(411)
                if (
                    not 0 < length <= 8192
                    or self.headers.get_content_type() != "application/json"
                ):
                    return self.send_error(400)
                self.connection.settimeout(10)
                data = self.rfile.read(length)
                if len(data) != length:
                    return self.send_error(400)
                if not gate.acquire(timeout=5):
                    return self.send_error(429)
                try:
                    if self.path != "/agent":
                        try:
                            if self.path == "/local-access-token":
                                if json.loads(data) != {}:
                                    raise ValueError("invalid token exchange")
                                code, result = access.issue()
                            elif self.path == "/discover":
                                if json.loads(data) != {}:
                                    raise ValueError("invalid discovery request")
                                grants = site.deploy["identities"]["noc"]["scopes"]
                                code, result = 200, {
                                    "protocol": 1,
                                    "capabilities": sorted(
                                        alias
                                        for alias, (route, _) in public_routes.items()
                                        if "invoke:" + route in grants
                                    ),
                                }
                            elif self.path == "/session":
                                code, result = negotiate(data)
                            elif self.path in (
                                "/history",
                                "/snapshot",
                                "/share-reference",
                            ):
                                code, result = observe(
                                    site,
                                    observation_config,
                                    "noc",
                                    data,
                                    self.path,
                                )
                            elif self.path == "/cancel":
                                code, result = cancel(site.host, rest_config, data)
                            else:
                                code, result = invoke(
                                    site.host,
                                    rest_config,
                                    "noc",
                                    public_routes,
                                    self.path,
                                    data,
                                )
                        except (ValueError, TypeError, KeyError):
                            return self.send_error(400)
                        except subprocess.TimeoutExpired:
                            return self.send_error(504)
                        body = json.dumps(result).encode()
                        self.send_response(code)
                        self.send_header("Cache-Control", "no-store")
                        self.send_header("Content-Type", "application/json")
                        self.send_header("Content-Length", str(len(body)))
                        self.end_headers()
                        self.wfile.write(body)
                        return
                    with subprocess.Popen(
                        [
                            site.host,
                            "run",
                            config,
                            "api",
                            "ag-ui",
                            "adapter.ag-ui@1",
                            request,
                        ],
                        stdout=subprocess.DEVNULL,
                        env={**os.environ, "RAYON_NUM_THREADS": "2"},
                    ) as worker:
                        try:
                            conn = http.client.HTTPConnection(
                                "127.0.0.1", guest_port, timeout=90
                            )
                            with contextlib.closing(conn):
                                deadline = time.monotonic() + 100
                                while True:
                                    try:
                                        conn.connect()
                                        break
                                    except ConnectionRefusedError:
                                        if (
                                            worker.poll() is not None
                                            or time.monotonic() > deadline
                                        ):
                                            raise TimeoutError("guest startup")
                                        time.sleep(0.1)
                                conn.request(
                                    "POST",
                                    "/agent",
                                    data,
                                    {
                                        "Authorization": "Bearer " + site.token,
                                        "Content-Type": "application/json",
                                    },
                                )
                                with conn.getresponse() as response:
                                    self.send_response(response.status)
                                    self.send_header(
                                        "Content-Type",
                                        response.getheader("Content-Type"),
                                    )
                                    self.end_headers()
                                    remaining = 262144
                                    while remaining:
                                        chunk = response.read1(min(8192, remaining))
                                        if not chunk:
                                            break
                                        self.wfile.write(chunk)
                                        self.wfile.flush()
                                        remaining -= len(chunk)
                        finally:
                            try:
                                worker.wait(timeout=5)
                            except subprocess.TimeoutExpired:
                                worker.kill()
                finally:
                    gate.release()

        with ThreadingHTTPServer(("127.0.0.1", port), Handler) as server:
            server.daemon_threads = False
            server.authority = f"127.0.0.1:{server.server_port}"
            with os.fdopen(
                os.open(token_path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w"
            ) as f:
                f.write(site.token)
            stack.callback(token_path.unlink, missing_ok=True)
            print("http://" + server.authority, flush=True)
            server.serve_forever()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, default=49414)
    parser.add_argument("--token-file", required=True, type=Path)
    parser.add_argument(
        "--web-assets",
        type=Path,
        help="Generated web project containing index.html and app.js",
    )
    parser.add_argument(
        "--state-dir",
        type=Path,
        help="Private directory for persistent synthetic execution state",
    )
    args = parser.parse_args()
    try:
        serve(args.port, args.token_file, args.web_assets, args.state_dir)
    except KeyboardInterrupt:
        pass
