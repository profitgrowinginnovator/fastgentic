"""Cloud Run HTTP entrypoint. One fixed operator identity per private service."""
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile
from http.server import BaseHTTPRequestHandler, HTTPServer

ROOT = Path(__file__).resolve().parent


def prepare(active):
    config = json.loads((ROOT / "deployment.json").read_bytes())
    public = json.loads((ROOT / "ingress.json").read_bytes())
    for filename, digest in public["files"].items():
        if hashlib.sha256((ROOT / filename).read_bytes()).hexdigest() != digest:
            raise ValueError("image payload digest mismatch")

    # Cloud Run mounts each secret into its own directory. Present the signed
    # provider with the operator's declared file layout inside a private tmpdir.
    for filename in public["secret_paths"]:
        projected = (
            Path("/run/fastgentic-volumes")
            / hashlib.sha256(filename.encode()).hexdigest()
            / "value"
        )
        destination = active / filename.lstrip("/")
        destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with projected.open("rb") as source:
            data = source.read(65537)
        if len(data) > 65536:
            raise ValueError("secret file exceeds limit")
        destination.write_bytes(data)
        destination.chmod(0o400)
    for filename in ("deployment.json", "health-deployment.json"):
        deployed = json.loads((ROOT / filename).read_bytes())
        for r in deployed["routes"].values():
            for field in ("component", "release"):
                r[field] = str(ROOT / r[field])
            for mount in r.get("files", []):
                mount["path"] = str(active / mount["path"].lstrip("/"))
        (active / filename).write_text(json.dumps(deployed))

    return config, public


def invoke(host, deployment, identity, routes, path, raw):
    payload = json.loads(raw)
    with tempfile.TemporaryDirectory() as temp:
        if path == "/resume":
            execution = payload["execution"]
            if not isinstance(execution, str) or not re.fullmatch(
                r"[A-Za-z0-9_-]{1,160}", execution
            ):
                raise ValueError("execution")
            args = [
                "resume",
                deployment,
                identity,
                execution,
            ]
        elif path.startswith("/invoke/") and path[8:] in routes:
            route, contract = routes[path[8:]]
            p = Path(temp) / "input.json"
            p.write_bytes(raw)
            args = [
                "run",
                deployment,
                identity,
                route,
                contract,
                p,
            ]
        else:
            return 404, {}
        proc = subprocess.run([host, *args], capture_output=True, timeout=180)
        if proc.returncode:
            return 422, {"error": "invocation rejected"}
        return 200, json.loads(proc.stdout)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, status, obj):
        data = json.dumps(obj, separators=(",", ":")).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/live":
            return self.reply(200, {"live": True})
        if self.path != "/health":
            return self.reply(404, {})
        store = config["execution_store"]
        try:
            proc = subprocess.run(
                [
                    ROOT / "fastgentic-host",
                    "run",
                    active / "health-deployment.json",
                    store["identity"],
                    store["route"],
                    store["contract"],
                    ROOT / "health-request.json",
                ],
                capture_output=True,
                timeout=120,
            )
            response = json.loads(proc.stdout) if proc.returncode == 0 else {}
            report = response.get("value", {})
            ready = (
                response.get("type") == "health"
                and report.get("ready") is True
                and report.get("health") == "healthy"
                and report.get("contract_version") == 1
                and report.get("schema") == 1
            )
        except (ValueError, OSError, subprocess.TimeoutExpired):
            ready = False
        self.reply(200 if ready else 503, {"ready": ready})

    def do_POST(self):
        try:
            self.connection.settimeout(10)
            if self.headers.get_content_type() != "application/json":
                return self.reply(415, {})
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 65536:
                return self.reply(413, {})
            raw = self.rfile.read(length)
            if len(raw) != length:
                raise ValueError("incomplete body")
            status, response = invoke(
                ROOT / "fastgentic-host",
                active / "deployment.json",
                public["identity"],
                public["routes"],
                self.path,
                raw,
            )
            self.reply(status, response)
        except (ValueError, TypeError, KeyError, TimeoutError):
            return self.reply(400, {"error": "invalid request"})
        except subprocess.TimeoutExpired:
            return self.reply(504, {"error": "execution deadline exceeded"})


if __name__ == "__main__":
    runtime = tempfile.TemporaryDirectory(prefix="fastgentic-")
    active = Path(runtime.name)
    config, public = prepare(active)
    server = HTTPServer(("0.0.0.0", int(os.environ.get("PORT", "8080"))), Handler)
    server.timeout = 0.5
    stopped = False

    def stop(*_):
        global stopped
        stopped = True

    signal.signal(signal.SIGTERM, stop)
    try:
        while not stopped:
            server.handle_request()
    finally:
        server.server_close()
