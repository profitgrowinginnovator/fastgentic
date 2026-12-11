"""Restart the complete loopback service with new credentials and the same durable state."""
import contextlib
import os
from pathlib import Path
import selectors
import signal
import subprocess
import tempfile

root = Path(__file__).resolve().parents[2]


@contextlib.contextmanager
def serve(work):
    token = work / "token"
    proc = subprocess.Popen(
        [
            "python3",
            root / "scripts/pr14/demo.py",
            "--token-file",
            token,
            "--port",
            "0",
            "--state-dir",
            os.path.relpath(work / "state"),
        ],
        stdout=subprocess.PIPE,
        text=True,
        start_new_session=True,
    )
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(proc.stdout, selectors.EVENT_READ)
            assert selector.select(timeout=60)
            endpoint = proc.stdout.readline().strip()
        assert endpoint.startswith("http://127.0.0.1:")
        yield endpoint, token
    finally:
        proc.send_signal(signal.SIGINT)
        try:
            proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait(timeout=5)


def client(endpoint, token, action, bookmark=""):
    return subprocess.check_output(
        ["node", root / "sdk/tests/restart.mjs", action],
        env={
            **os.environ,
            "FG_URL": endpoint,
            "FG_TOKEN_FILE": str(token),
            "FG_BOOKMARK": bookmark,
        },
        text=True,
        timeout=240,
    )


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    with serve(work) as (url, token):
        bookmark = client(url, token, "start")
        expired = work / "expired"
        expired.write_bytes(token.read_bytes())
    with serve(work) as (url, token):
        assert token.read_bytes() != expired.read_bytes()
        client(url, expired, "expired", bookmark)
        print(client(url, token, "restore", bookmark), flush=True)
