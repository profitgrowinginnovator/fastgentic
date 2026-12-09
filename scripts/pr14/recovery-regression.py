"""Exercise the hosted recovery gate on loopback using prebuilt signed mobile fixtures."""
from contextlib import closing
from pathlib import Path
import http.client
import json
import os
import signal
import socket
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[2]


def run(work):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    token_file = work / "mobile-token"
    env = {**os.environ, "RUNNER_TEMP": str(work)}
    pid_file = work / "fastgentic-demo.pid"

    def stage(name, *, check=True):
        return subprocess.run([sys.executable, "scripts/pr14/hosted/recovery.py", name, work, str(port)],
                              cwd=root, env=env, timeout=120, check=check, capture_output=True, text=True)

    def post(path, body, credential, expected=200):
        with closing(http.client.HTTPConnection("127.0.0.1", port, timeout=120)) as conn:
            conn.request("POST", path, json.dumps(body), {"Content-Type": "application/json",
                                                        "Authorization": "Bearer " + credential})
            response = conn.getresponse()
            if response.status != expected:
                raise RuntimeError(f"{path} returned {response.status}, expected {expected}")
            data = response.read()
            if expected == 200:
                return data.decode() if path == "/agent" else json.loads(data)

    def login():
        return post("/local-access-token", {}, token_file.read_text())["access_token"]

    first = subprocess.Popen([sys.executable, "scripts/pr14/demo.py", "--port", str(port), "--state-dir",
                              work / "state", "--token-file", token_file], cwd=root, env=env)
    pid_file.write_text(str(first.pid))
    try:
        for _ in range(120):
            if first.poll() is not None:
                raise RuntimeError("fixture exited before issuing a credential")
            if token_file.exists() and token_file.stat().st_size:
                break
            time.sleep(0.25)
        else:
            raise TimeoutError("fixture startup")
        record = post("/invoke/network.topology", {"node": "edge-a"}, login())
        assert "field-tech" in record["output_json"]
        stage("checkpoint")
        before = (work / "ios-durable-before.json").read_text()
        stream = post("/agent", {"threadId": "network", "runId": "recovery-regression",
                                "messages": [{"id": "question", "role": "user", "content": "edge-a"}],
                                "state": {}, "tools": [], "context": [], "forwardedProps": {}}, login())
        assert "RUN_FINISHED" in stream and "field-tech" in stream
        # Negative control: the additional signed invocation really must be detected.
        mismatch = stage("verify", check=False)
        assert mismatch.returncode and "restoration changed durable data" in mismatch.stderr
        print("Checkpoint before the assistant finished:", json.loads(before))
        print("After the assistant finished:", (work / "ios-durable-after.json").read_text())
        stage("checkpoint")
        old_token = login()
        stage("restart")
        post("/snapshot", {"execution": record["execution"]}, old_token, 401)
        restored = post("/snapshot", {"execution": record["execution"]}, login())
        assert (restored["execution"], restored["output_json"]) == (record["execution"], record["output_json"])
        stage("verify")
        print("After backend replacement and authenticated restore:", (work / "ios-durable-after.json").read_text())
    finally:
        first.terminate()
        first.wait(timeout=10)
        pid = int(pid_file.read_text())
        if pid != first.pid:
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                pass


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        run(Path(directory))
