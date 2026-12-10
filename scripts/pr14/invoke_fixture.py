"""Invoke a signed workspace with the host for isolated PR-14 tests."""
import json
from pathlib import Path
import re
import subprocess
import tempfile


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
