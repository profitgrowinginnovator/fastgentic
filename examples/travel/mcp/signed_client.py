"""Invoke the travel supplier through the signed outbound WASI MCP client."""
import hashlib
import json
from pathlib import Path
import runpy
import subprocess

root = Path(__file__).resolve().parents[3]


def exercise(work, port, bearer):
    profile = root / "target/pr-08/profile"
    host = root / "target/pr-11/runtime/fastgentic-host"
    pins = json.loads((root / "docs/evidence/pr-11/runtime.json").read_bytes())["binaries"]
    if hashlib.sha256(host.read_bytes()).hexdigest() != pins["fastgentic-host"]:
        raise ValueError("host digest differs from the qualified runtime")

    def write(name, value):
        path = work / name
        path.write_text(json.dumps(value))
        return path

    mount = work / "connection"
    mount.mkdir()
    addr = f"127.0.0.1:{port}"
    write("connection/connection.json", {"address": addr, "bearer": bearer})
    grants = ["fs:mcp-client", "tcp:connect:" + addr,
              *["mcp:tool:" + name for name in ("flight_status", "search_alternatives", "book_option")]]
    route = dict(capability="mcp-client", contract="local.mcp-client@1", max_grants=grants,
                 files=[dict(scope="fs:mcp-client", path=str(mount), guest_path="/peer", read_only=True)])
    bindings = write("bindings.json", dict(routes={"supplier": route},
                     identities={"tester": dict(actor="tester", tenant="travel", scopes=["invoke:supplier", *grants])},
                     execution_limits=dict(fuel=200000000, deadline_ms=30000, dispatch_depth=8)))
    key = work / "test.pem"
    subprocess.run(["openssl", "genpkey", "-algorithm", "ED25519", "-out", key], check=True, timeout=15)
    release = work / "signed"
    runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"](
        profile / "local-mcp.wasm", profile / "local-mcp.lock.json", bindings, key,
        "local-supplier-test", "travel", 4102444800000, release)

    def call(name, arguments):
        request = write("request.json", {"method": "tools/call", "params": {"name": name, "arguments": arguments}})
        output = subprocess.check_output([host, "run", release / "deployment.json",
                  "tester", "supplier", "local.mcp-client@1", request], text=True, timeout=90)
        response = json.loads(output)
        assert not response.get("isError"), response
        return response["structuredContent"]

    assert call("flight_status", {"flight": "FG101"})["status"] == "cancelled"
    assert len(call("search_alternatives", {"flight": "FG101"})["offers"]) == 2
    args = {"case_id": "SIGNED1", "option": "flight-1930"}
    assert call("book_option", args) == call("book_option", args)
    print("Signed WASI client verified flight status, search and repeat reservation", flush=True)
