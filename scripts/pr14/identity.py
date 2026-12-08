"""SDK bearer authentication with real TLS Vault and signed OIDC provider invocation."""
import copy
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import threading
import time

root = Path(__file__).resolve().parents[2]
fixture = runpy.run_path(str(root / "scripts/pr10/identity-profile.py"))
host = root / "target/pr-11/runtime/fastgentic-host"


def run(profile, binding, token, issue, scopes, api, operator):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            if self.path != "/identity/delegate":
                return self.send_error(404)
            authority = f"127.0.0.1:{self.server.server_port}"
            if (
                self.headers.get("Host") != authority
                or self.headers.get("Origin", "http://" + authority)
                != "http://" + authority
            ):
                return self.send_error(403)
            auth = self.headers.get("Authorization", "")
            if not auth.startswith("Bearer ") or not 1 <= len(auth[7:]) <= 8192:
                return self.send_error(401)
            self.connection.settimeout(5)
            try:
                size = int(self.headers["Content-Length"])
                if (
                    not 0 < size <= 8192
                    or self.headers.get_content_type() != "application/json"
                ):
                    return self.send_error(400)
                command = json.loads(self.rfile.read(size))
                if set(command) != {"scopes"} or not isinstance(
                    command["scopes"], list
                ):
                    return self.send_error(400)
                with tempfile.TemporaryDirectory() as tmp:
                    work = Path(tmp)
                    private = work / "binding"
                    private.mkdir(mode=0o700)
                    for name in ("session", "ca.der", "config.json"):
                        shutil.copyfile(binding / name, private / name)
                    (private / "id-token").write_text(auth[7:])
                    config = copy.deepcopy(profile)
                    config["routes"]["identity"]["files"][0]["path"] = str(private)
                    (work / "deployment").write_text(json.dumps(config))
                    (work / "input").write_text(
                        json.dumps({"op": "delegate", **command})
                    )
                    result = subprocess.run(
                        [
                            host,
                            "run",
                            work / "deployment",
                            "reviewer",
                            "identity",
                            "local.identity@1",
                            work / "input",
                        ],
                        capture_output=True,
                        timeout=90,
                    )
                if result.returncode:
                    return self.send_error(403)
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(result.stdout)))
                self.end_headers()
                self.wfile.write(result.stdout)
            except (ValueError, TypeError, TimeoutError, subprocess.TimeoutExpired):
                self.send_error(400)

    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:

            def check(label, credential, allowed):
                subprocess.run(
                    ["node", root / "sdk/tests/identity.mjs", str(allowed)],
                    env={
                        **os.environ,
                        "FG_URL": f"http://127.0.0.1:{server.server_port}",
                        "FG_BEARER": credential,
                    },
                    check=True,
                    timeout=180,
                )
                print(label, "passed", flush=True)

            check("Valid OIDC session and delegation attenuation", token, True)
            cfg = json.loads((binding / "config.json").read_bytes())
            (binding / "config.json").write_text(
                json.dumps({**cfg, "audience": "another-service"})
            )
            check("Wrong audience rejected", token, False)
            (binding / "config.json").write_text(json.dumps(cfg))

            def role(tenant, ttl):
                api(
                    "identity/oidc/role/fastgentic",
                    operator,
                    dict(
                        key="fastgentic",
                        ttl=ttl,
                        template=json.dumps(
                            dict(tenant=tenant, actor="reviewer", grants=scopes)
                        ),
                    ),
                )

            role("other", "1h")
            check("Foreign signed tenant rejected", issue(), False)
            role("acme", "2s")
            expired = issue()
            time.sleep(2.1)
            check("Expired token rejected", expired, False)
            api("auth/token/revoke-self", (binding / "session").read_text(), {})
            check("Revoked session rejected", token, False)
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        wasm = root / "target/pr-10/identity-profile/infrastructure.wasm"
        fixture["vault"]["check"](
            work,
            oidc=lambda *args: fixture["qualify"](
                work, wasm, *args, on_signed_profile=run
            ),
        )
