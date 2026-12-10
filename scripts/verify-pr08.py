"""Exercise signed invoice and MCP releases over authenticated loopback with a browser."""
import asyncio
import hashlib
import json
import os
import secrets
import socket
import subprocess
import sys
import tempfile
import time
import runpy
from pathlib import Path
from http.client import HTTPConnection

root = Path(__file__).resolve().parents[1]
out = root / "target/pr-08"
host = (
    Path(
        os.environ.get("FASTGENTIC_FROZEN_BINARIES", root / "target/pr-06a-production")
    )
    / "fastgentic-host"
)
compiler = host.with_name("fastgentic-compiler")
version = "2025-11-25"
mime = "text/html;profile=mcp-app"


def write(path, data):
    path.write_text(json.dumps(data) + "\n")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def package(work, port, token):
    pack = runpy.run_path(str(root / "scripts/package-infrastructure.py"))["package"]
    key = work / "key.pem"
    subprocess.run(
        ["openssl", "genpkey", "-algorithm", "ED25519", "-out", key], check=True
    )
    scopes = [
        "invoke:validate",
        "tcp:listen:127.0.0.1:" + str(port),
        "http:token-sha256:" + hashlib.sha256(token.encode()).hexdigest(),
    ]
    wasm = out / "application/application.wasm"
    app_hash = digest(wasm)
    profile = json.loads((out / "profile/definition.json").read_bytes())
    assert profile["bindings"]["mcp"]["application_sha256"] == app_hash
    write(work / "app.lock", {"composed": app_hash})
    for name, file, lock, route, contract, grants in [
        ("app", wasm, work / "app.lock", "validate", "invoice.validate@1", []),
        (
            "infra",
            out / "profile/local-mcp.wasm",
            out / "profile/local-mcp.lock.json",
            "mcp",
            "local.mcp@1",
            scopes,
        ),
    ]:
        bindings = work / (name + ".json")
        write(
            bindings,
            {
                "routes": {
                    route: {
                        "capability": route,
                        "contract": contract,
                        "max_grants": grants,
                    }
                },
                "identities": {},
            },
        )
        pack(file, lock, bindings, key, "fixture", "acme", 4102444800000, work / name)
    deploy = json.loads((work / "infra/deployment.json").read_bytes())
    for name, folder in [("validate", "app"), ("mcp", "infra")]:
        route = json.loads((work / folder / "deployment.json").read_bytes())["routes"][
            name
        ]
        route.update(
            component=str(work / folder / route["component"]),
            release=str(work / folder / route["release"]),
            infrastructure=folder == "infra",
        )
        deploy["routes"][name] = route
    deploy.update(
        identities={
            "operator": {
                "tenant": "acme",
                "actor": "alice",
                "scopes": ["invoke:mcp", *scopes],
            }
        },
        execution_limits={
            "fuel": 2000000000,
            "deadline_ms": 120000,
            "dispatch_depth": 8,
        },
    )
    write(work / "deploy.json", deploy)
    write(work / "input.json", {"listen": f"127.0.0.1:{port}"})


async def text_sdk(port, token):
    import httpx
    from mcp import ClientSession
    from mcp.client.streamable_http import streamable_http_client

    async with httpx.AsyncClient(
        headers={"Authorization": "Bearer " + token}, timeout=15, trust_env=False
    ) as client:
        async with streamable_http_client(
            f"http://127.0.0.1:{port}/mcp", http_client=client
        ) as (reader, writer, _):
            async with ClientSession(reader, writer) as session:
                init = await session.initialize()
                assert init.protocolVersion == version
                tools = await session.list_tools()
                assert [t.name for t in tools.tools] == [
                    "validate"
                ] and not tools.tools[0].meta
                assert not (await session.list_resources()).resources
                output = await session.call_tool("validate", {"approved": True})
                assert (
                    output.structuredContent == {"approved": True}
                    and json.loads(output.content[0].text) == output.structuredContent
                )
                return output.structuredContent


def run():
    override = os.environ.get("FASTGENTIC_QUALIFICATION_PINS")
    if override:
        pins = json.loads(Path(override).read_bytes())
    else:
        pins = json.loads((root / "docs/evidence/pr-06a/scaling.json").read_bytes())["frozen"]
    for path in (host, compiler):
        assert digest(path) == pins[path.name]
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        work = Path(tmp)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        token = secrets.token_urlsafe(40)
        package(work, port, token)
        text_mode = "--text-sdk" in sys.argv
        with (out / ("text-host.log" if text_mode else "host.log")).open("w") as log:
            proc = subprocess.Popen(
                [
                    host,
                    "run",
                    work / "deploy.json",
                    "operator",
                    "mcp",
                    "local.mcp@1",
                    work / "input.json",
                ],
                stdout=log,
                stderr=log,
            )
            try:
                headers = {
                    "Authorization": "Bearer " + token,
                    "Content-Type": "application/json",
                    "Accept": "application/json, text/event-stream",
                }

                def http(method, body, extra=None):
                    conn = HTTPConnection("127.0.0.1", port, timeout=14)
                    try:
                        conn.request(
                            method,
                            "/mcp",
                            json.dumps(body) if body is not None else None,
                            {**headers, **(extra or {})},
                        )
                        res = conn.getresponse()
                        return (
                            res.status,
                            dict((k.lower(), v) for k, v in res.getheaders()),
                            res.read(),
                        )
                    finally:
                        conn.close()

                until = time.monotonic() + 200
                while time.monotonic() < until:
                    if proc.poll() is not None:
                        raise RuntimeError((out / "host.log").read_text())
                    try:
                        assert (
                            http("POST", {}, {"Authorization": "Bearer rejected"})[0]
                            == 401
                        )
                        break
                    except ConnectionRefusedError:
                        time.sleep(0.25)
                else:
                    raise TimeoutError("guest listener startup")
                assert (
                    http("POST", {}, {"Origin": "https://untrusted.invalid"})[0] == 403
                )
                if text_mode:
                    result = asyncio.run(
                        asyncio.wait_for(text_sdk(port, token), timeout=45)
                    )
                    assert proc.wait(timeout=30) == 0
                    write(
                        out / "text-report.json",
                        {
                            "result": result,
                            "sdk": "mcp 1.26.0",
                            "profile": digest(out / "profile/local-mcp.wasm"),
                        },
                    )
                    return
                serial = 0

                def rpc(method, params):
                    nonlocal serial
                    serial += 1
                    status, h, b = http(
                        "POST",
                        dict(jsonrpc="2.0", id=serial, method=method, params=params),
                    )
                    assert status == 200, (status, b)
                    if h["content-type"] == "text/event-stream":
                        assert b.startswith(b": accepted\n\n") and b.endswith(
                            b"\n\n"
                        ), b
                        b = b.split(b"data: ", 1)[1]
                    if method == "initialize":
                        headers.update(
                            {
                                "Mcp-Session-Id": h["mcp-session-id"],
                                "MCP-Protocol-Version": version,
                            }
                        )
                    msg = json.loads(b)
                    assert msg["id"] == serial
                    return msg

                init = rpc(
                    "initialize",
                    dict(
                        protocolVersion=version,
                        capabilities={
                            "extensions": {
                                "io.modelcontextprotocol/ui": {"mimeTypes": [mime]}
                            }
                        },
                        clientInfo={"name": "reference-host", "version": "1"},
                    ),
                )
                assert init["result"]["protocolVersion"] == version
                assert (
                    http(
                        "POST",
                        {"jsonrpc": "2.0", "method": "notifications/initialized"},
                    )[0]
                    == 202
                )
                assert http("GET", None)[0] == 405
                assert http("POST", {}, {"Mcp-Session-Id": "other"})[0] == 404
                (tool,) = rpc("tools/list", {})["result"]["tools"]
                uri = tool["_meta"]["ui"]["resourceUri"]
                assert tool["name"] == "validate"
                (resource,) = rpc("resources/list", {})["result"]["resources"]
                assert resource["uri"] == uri
                (content,) = rpc("resources/read", {"uri": uri})["result"]["contents"]
                assert (
                    content["mimeType"] == mime
                    and hashlib.sha256(content["text"].encode()).hexdigest() in uri
                )
                assert "error" in rpc("tools/call", {"name": "save", "arguments": {}})
                assert "error" in rpc(
                    "tools/call",
                    {"name": "validate", "arguments": {"approved": "true"}},
                )
                call = {"name": "validate", "arguments": {"approved": True}}
                result = rpc("tools/call", call)["result"]
                assert (
                    json.loads(result["content"][0]["text"])
                    == result["structuredContent"]
                    == {"approved": True}
                )
                action = {**call, "_meta": {"fastgentic/action": result["_meta"]}}
                assert (
                    rpc(
                        "tools/call",
                        {
                            **call,
                            "_meta": {
                                "fastgentic/action": {
                                    "session": "another",
                                    "revision": 1,
                                }
                            },
                        },
                    )["error"]["code"]
                    == -32001
                )
                os.environ.setdefault("PLAYWRIGHT_BROWSERS_PATH", str(out / "browsers"))
                submitted = []
                from playwright.sync_api import sync_playwright

                with sync_playwright() as pw:
                    browser = pw.chromium.launch(headless=True, chromium_sandbox=True, channel=os.environ.get("PLAYWRIGHT_CHANNEL"))
                    try:
                        page = browser.new_page()

                        def submit(source, params):
                            assert source["frame"] == page.main_frame
                            assert params["name"] == "validate"
                            submitted.append(params)
                            return {
                                k: v
                                for k, v in rpc("tools/call", params).items()
                                if k in ("result", "error")
                            }

                        page.expose_binding("submitToServer", submit)
                        page.goto((root / "scripts/pr08/client.html").as_uri())
                        page.evaluate(
                            "([html,result]) => openApp(html,result)",
                            [content["text"], result],
                        )
                        frame = page.frame_locator("iframe")
                        button = frame.get_by_role("button", name="Check approval")
                        frame.get_by_role("checkbox").uncheck()
                        button.click(timeout=8000)
                        frame.get_by_text(
                            "The capability declined this request.", exact=True
                        ).wait_for(timeout=8000)
                        frame.get_by_role("checkbox").check()
                        button.click()
                        frame.get_by_text('{"approved":true}', exact=True).wait_for(
                            timeout=8000
                        )
                        chrome_version = browser.version
                    finally:
                        browser.close()
                assert len(submitted) == 2
                assert rpc("tools/call", submitted[-1])["error"]["code"] == -32001
                assert rpc("tools/call", action)["error"]["code"] == -32001
                active = HTTPConnection("127.0.0.1", port, timeout=15)
                serial += 1
                active.request(
                    "POST",
                    "/mcp",
                    json.dumps(
                        dict(jsonrpc="2.0", id=serial, method="tools/call", params=call)
                    ),
                    headers,
                )
                status, _, _ = http(
                    "POST",
                    {
                        "jsonrpc": "2.0",
                        "method": "notifications/cancelled",
                        "params": {"requestId": serial},
                    },
                )
                assert status == 202, status
                cancelled = active.getresponse().read()
                active.close()
                assert b'"code":-32800' in cancelled, cancelled
                before = rpc("tools/call", call)["result"]["_meta"]["revision"]
                detached = HTTPConnection("127.0.0.1", port, timeout=15)
                serial += 1
                detached.request(
                    "POST",
                    "/mcp",
                    json.dumps(
                        dict(jsonrpc="2.0", id=serial, method="tools/call", params=call)
                    ),
                    headers,
                )
                detached_reply = detached.getresponse()
                assert detached_reply.readline() == b": accepted\n"
                detached.close()
                detached_reply.close()
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    status, _, body = http(
                        "POST",
                        dict(jsonrpc="2.0", id="ready", method="ping", params={}),
                    )
                    if status == 200:
                        assert json.loads(body)["result"] == {}
                        break
                    assert status == 503, status
                    time.sleep(0.05)
                else:
                    raise TimeoutError("disconnect cleanup")
                assert (
                    rpc("tools/call", call)["result"]["_meta"]["revision"] == before + 2
                )
                assert http("DELETE", None)[0] == 200
                assert proc.wait(timeout=30) == 0
                report = {
                    "host": digest(host),
                    "compiler": digest(compiler),
                    "application": digest(out / "application/application.wasm"),
                    "infrastructure": digest(out / "profile/local-mcp.wasm"),
                    "browser": chrome_version,
                    "resource": uri,
                    "rpc_requests": serial,
                    "cancelled": True,
                    "disconnect_reuse": True,
                    "stale_action_rejected": True,
                }
                write(out / "report.json", report)
                print(json.dumps(report))
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait(timeout=5)


if __name__ == "__main__":
    run()
