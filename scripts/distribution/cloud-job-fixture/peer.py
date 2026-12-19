"""Isolated metadata, Run API and private HTTPS service test peers."""
import hashlib
import json
from pathlib import Path
import ssl
import subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
from urllib.parse import parse_qs, urlparse

resource = "projects/synthetic/locations/test/services/qualification"
url = "https://qualification.run.app"
candidate = "https://candidate.run.app"
base = "/computeMetadata/v1/instance/service-accounts/default/"


gateway_bearer = Path("/fixture/gateway-bearer").read_text(encoding="ascii")
if len(gateway_bearer) != 64 or not gateway_bearer.isalnum():
    raise ValueError("invalid synthetic gateway fixture")


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def respond(self, status, data):
        payload = data.encode() if isinstance(data, str) else json.dumps(data).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        parsed = urlparse(self.path)
        if self.headers["Host"] == "metadata.google.internal" and self.headers["Metadata-Flavor"] == "Google":
            if parsed.path == base + "token":
                return self.respond(200, {"access_token": "fixture-api"})
            if parsed.path == base + "identity" and parse_qs(parsed.query) == {"audience": [url]}:
                return self.respond(200, "fixture-identity")
        if (self.headers["Host"] == "run.googleapis.com" and parsed.path == "/v2/" + resource
                and self.headers["Authorization"] == "Bearer fixture-api"):
            return self.respond(200, {"uri": url, "trafficStatuses": [{"uri": candidate}]})
        self.respond(403, {})

    def do_POST(self):
        data = self.rfile.read(int(self.headers["Content-Length"]))
        if (self.headers.get_all("X-Serverless-Authorization") != ["Bearer fixture-identity"]
                or self.headers.get_all("Authorization") != ["Bearer " + gateway_bearer]
                or self.headers.get_all("Idempotency-Key") != ["cloud-job-" + hashlib.sha256(data).hexdigest()]):
            return self.respond(403, {})
        if self.headers["Host"] == "qualification.run.app" and self.path == "/resume":
            if json.loads(data) != {"execution": "fixture-1"}:
                return self.respond(403, {})
            subprocess.run(["psql", "-h", "/tmp", "-U", "postgres", "-v", "ON_ERROR_STOP=1", "-c",
                            "UPDATE fastgentic_state.executions SET status='Completed' WHERE id='fixture-1'"],
                           check=True, stdout=subprocess.DEVNULL, timeout=5)
            return self.respond(200, {"execution": "fixture-1", "status":"completed"})
        if (self.headers["Host"] == "candidate.run.app" and self.path == "/invoke/hello.echo"
                and data == b'{"message":"hello"}'):
            return self.respond(200, {"execution": "fixture-1", "status": "completed",
                                      "output_json": '{"message":"hello"}'})
        self.respond(403, {})


metadata = ThreadingHTTPServer(("0.0.0.0", 80), Handler)
secure = ThreadingHTTPServer(("0.0.0.0", 443), Handler)
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
tls.minimum_version = ssl.TLSVersion.TLSv1_2
tls.load_cert_chain("/tls/server.crt", "/tls/server.key")
secure.socket = tls.wrap_socket(secure.socket, server_side=True)
Thread(target=metadata.serve_forever, daemon=True).start()
secure.serve_forever()
