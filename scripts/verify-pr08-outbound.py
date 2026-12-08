"""Run a signed outbound WASI client against the official SDK over loopback."""
from pathlib import Path
import secrets
import json
import subprocess
import socket
import sys
import tempfile
import time
import runpy
import hashlib
import os

root = Path(__file__).resolve().parents[1]
out = root / "target/pr-08"
host = (
    Path(
        os.environ.get("FASTGENTIC_FROZEN_BINARIES", root / "target/pr-06a-production")
    )
    / "fastgentic-host"
)
if os.environ.get("FASTGENTIC_QUALIFICATION_PINS"):
    assert (
        hashlib.sha256(host.read_bytes()).hexdigest()
        == json.loads(Path(os.environ["FASTGENTIC_QUALIFICATION_PINS"]).read_bytes())[
            "fastgentic-host"
        ]
    )


def write(p, data):
    p.write_text(json.dumps(data) + "\n")


with tempfile.TemporaryDirectory(dir=out) as tmp:
    work = Path(tmp)
    peer = work / "peer"
    peer.mkdir()
    token = secrets.token_urlsafe(40)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    addr = f"127.0.0.1:{port}"
    write(peer / "connection.json", dict(address=addr, bearer=token))
    write(work / "settings", dict(token=token, port=port))
    key = work / "test.pem"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key], check=True
    )
    grants = ["fs:mcp-client", "tcp:connect:" + addr, "mcp:tool:echo", "mcp:discover"]
    binding = dict(
        capability="mcp-client",
        contract="local.mcp-client@1",
        max_grants=grants,
        files=[
            dict(
                scope="fs:mcp-client",
                path=str(peer),
                guest_path="/peer",
                read_only=True,
            )
        ],
    )
    write(
        work / "bindings",
        dict(
            routes={"mcp-client": binding},
            identities={
                "alice": dict(
                    actor="alice", tenant="acme", scopes=["invoke:mcp-client", *grants]
                )
            },
            execution_limits=dict(fuel=200000000, deadline_ms=30000, dispatch_depth=8),
        ),
    )
    pkg = work / "pkg"
    runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"](
        out / "profile/local-mcp.wasm",
        out / "profile/local-mcp.lock.json",
        work / "bindings",
        key,
        "fixture",
        "acme",
        4102444800000,
        pkg,
    )
    with (out / "outbound-peer.log").open("w") as log:
        server = subprocess.Popen(
            [sys.executable, root / "scripts/pr08/peer.py", work / "settings"],
            stdout=log,
            stderr=log,
        )
        try:
            for _ in range(80):
                if server.poll() is not None:
                    raise RuntimeError("peer startup")
                with socket.socket() as sock:
                    if sock.connect_ex(("127.0.0.1", port)) == 0:
                        break
                time.sleep(0.1)
            else:
                raise TimeoutError("peer startup")
            write(
                work / "input",
                dict(
                    method="tools/call",
                    params=dict(name="echo", arguments={"value": True}),
                ),
            )
            cmd = [
                host,
                "run",
                pkg / "deployment.json",
                "alice",
                "mcp-client",
                "local.mcp-client@1",
                work / "input",
            ]
            result = subprocess.run(cmd, capture_output=True, text=True, timeout=220)
            assert result.returncode == 0, result.stderr
            rpc = json.loads(result.stdout)
            assert not rpc.get("isError") and json.loads(rpc["content"][0]["text"]) == {
                "value": True
            }, rpc
            write(
                out / "outbound-report.json",
                dict(
                    sdk="mcp 1.26.0",
                    profile=hashlib.sha256(
                        (out / "profile/local-mcp.wasm").read_bytes()
                    ).hexdigest(),
                    result=rpc,
                ),
            )
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait(timeout=5)
