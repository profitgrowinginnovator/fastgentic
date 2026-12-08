"""Private Cloud Run scheduler dispatcher. Invoker IAM authenticates the Scheduler job."""
import http.client
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
import subprocess
from urllib.parse import urlencode, urlsplit

from tick import tick


def discover(query):
    result = subprocess.run(
        ["psql", "-XAtqw", "-v", "ON_ERROR_STOP=1", "-c", query],
        capture_output=True,
        text=True,
        check=True,
        timeout=10,
        env={
            **os.environ,
            "PGSSLMODE": "verify-full",
            "PGCONNECT_TIMEOUT": "5",
            "PGOPTIONS": "-c statement_timeout=5000 -c default_transaction_read_only=on",
        },
    )
    return result.stdout.splitlines()


def identity_token(audience):
    conn = http.client.HTTPConnection("metadata.google.internal", timeout=3)
    try:
        path = "/computeMetadata/v1/instance/service-accounts/default/identity?"
        conn.request(
            "GET",
            path + urlencode({"audience": audience}),
            headers={"Metadata-Flavor": "Google"},
        )
        response = conn.getresponse()
        token = response.read(16385)
        if (
            response.status != 200
            or len(token) > 16384
            or not token
            or any(c < 33 or c > 126 for c in token)
        ):
            raise RuntimeError("dispatcher identity unavailable")
        return token.decode("ascii")
    finally:
        conn.close()


def deliver(audience, execution):
    # Operator configuration is the sole source of the service audience and destination.
    dest = urlsplit(audience)
    if (
        dest.scheme != "https"
        or dest.path not in ("", "/")
        or dest.query
        or dest.fragment
        or dest.username
        or dest.password
        or dest.port
        or not dest.hostname
        or not dest.hostname.endswith(".run.app")
    ):
        raise ValueError("invalid private service URL")
    conn = http.client.HTTPSConnection(dest.hostname, timeout=185)
    try:
        conn.request(
            "POST",
            "/resume",
            json.dumps({"execution": execution}),
            headers={
                "Authorization": "Bearer " + identity_token(audience),
                "Content-Type": "application/json",
            },
        )
        response = conn.getresponse()
        data = response.read(65537)
        if response.status != 200 or len(data) > 65536:
            raise RuntimeError("resume rejected")
        return json.loads(data)
    finally:
        conn.close()


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/tick":
            return self.send_error(404)
        if (
            self.headers.get("Transfer-Encoding")
            or self.headers.get("Content-Length", "0") != "0"
        ):
            return self.send_error(400)
        try:
            count = tick(
                discover,
                lambda execution: deliver(
                    os.environ["FASTGENTIC_SERVICE_URL"], execution
                ),
            )
        except (
            OSError,
            ValueError,
            KeyError,
            RuntimeError,
            subprocess.SubprocessError,
            http.client.HTTPException,
        ):
            return self.send_error(503, "tick incomplete")
        data = json.dumps({"dispatched": count}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    HTTPServer(
        ("0.0.0.0", int(os.environ.get("PORT", "8080"))), Handler
    ).serve_forever()
