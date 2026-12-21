"""Run the headless and browser consumers against the signed local protocol profile."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import selectors
import signal
import subprocess
import tempfile
import time
from playwright.sync_api import expect, sync_playwright

root = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser()
parser.add_argument("--web-assets", type=Path)
args = parser.parse_args()
assets = ["--web-assets", args.web_assets.resolve()] if args.web_assets else []
with tempfile.TemporaryDirectory() as tmp:
    key = Path(tmp) / "token"
    server = subprocess.Popen(
        [
            "python3",
            root / "scripts/pr14/demo.py",
            "--port",
            "0",
            "--token-file",
            key,
            *assets,
        ],
        stdout=subprocess.PIPE,
        text=True,
        start_new_session=True,
    )
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(server.stdout, selectors.EVENT_READ)
            if not selector.select(timeout=60):
                raise TimeoutError("server startup")
            endpoint = server.stdout.readline().strip()
        assert endpoint.startswith("http://127.0.0.1:")
        start = time.monotonic()
        result = subprocess.check_output(
            ["node", root / "target/pr-14/headless.mjs"],
            env={
                **os.environ,
                "FASTGENTIC_ENDPOINT": endpoint,
                "FASTGENTIC_TOKEN_FILE": str(key),
            },
            timeout=140,
            text=True,
        )
        assert '"engineer":"field-tech"' in result
        print(
            "headless",
            result.strip(),
            "seconds",
            round(time.monotonic() - start, 3),
            flush=True,
        )
        subprocess.run(
            ["node", root / "sdk/tests/delegation.mjs"],
            env={
                **os.environ,
                "FASTGENTIC_ENDPOINT": endpoint,
                "FASTGENTIC_TOKEN_FILE": str(key),
            },
            timeout=240,
            check=True,
        )
        with sync_playwright() as pw:
            browser = pw.chromium.launch()
            page = browser.new_page()
            start = time.monotonic()
            page.on(
                "response",
                lambda response: print(
                    "POST", response.url.rsplit("/", 1)[-1], response.status, flush=True
                )
                if response.request.method == "POST"
                else None,
            )
            page.on(
                "pageerror", lambda exc: print("browser error", str(exc), flush=True)
            )
            page.goto(endpoint)
            page.get_by_role("button", name="Look up node").wait_for()
            print(
                "browser",
                browser.version,
                "initial render seconds",
                round(time.monotonic() - start, 3),
                flush=True,
            )
            navigation = page.get_by_role("navigation", name="Network desk")
            if args.web_assets is None:
                link = navigation.get_by_role("link", name="Topology workspace")
                link.focus()
                page.keyboard.press("Enter")
                assert page.evaluate("location.hash") == "#topology-workspace"
                page.keyboard.press("Tab")
                assert page.get_by_role("button", name="Read topology record").evaluate(
                    "(button)=>button===document.activeElement"
                )
                assert page.locator("html").get_attribute("lang") == "en"
                assert page.get_by_role("main").count() == 1
                print(
                    "Keyboard navigation reached embedded workspace; labelled landmarks and workspace focus verified",
                    flush=True,
                )
            page.get_by_label("Local access token").fill(key.read_text())
            posts = []
            page.on(
                "request", lambda req: posts.append(1) if req.method == "POST" else None
            )
            start = time.monotonic()
            page.get_by_role("button", name="Look up node").click()
            page.wait_for_function(
                "document.querySelector('output')?.textContent.includes('field-tech')",
                timeout=140000,
            )
            assert len(posts) == 1
            print(
                "browser result",
                page.locator("output").first.text_content(),
                "one POST; seconds",
                round(time.monotonic() - start, 3),
                flush=True,
            )
            with page.expect_response(
                lambda response: response.request.method == "POST"
                and response.url == endpoint + "/invoke/network.topology",
                timeout=140000,
            ) as sent:
                page.get_by_role("button", name="Read topology record").click()
            response = sent.value
            assert response.status == 200
            receipt = response.json()
            assert receipt["status"] == "completed"
            record = json.loads(receipt["output_json"])
            assert record["engineer"] == "field-tech"
            assert record["node"] == "edge-a"
            workspace = page.get_by_role("region", name="Read topology record")
            panel = workspace.get_by_role("region", name="Network incident assignment")
            expect(panel).to_be_visible()
            expect(panel.locator("dd")).to_have_text(
                [record["node"], record["link"], record["engineer"]]
            )
            assert len(posts) == 2
            print("workspace record matches signed response; one additional POST", flush=True)
            if args.web_assets is None:
                onboarding = page.get_by_role("region", name="Customer onboarding")
                action = onboarding.get_by_role("button", name="Record onboarding")
                action.click()
                expect(onboarding.locator("output")).to_contain_text(
                    "awaiting_consent", timeout=140000
                )
                onboarding.get_by_label("Consent received").check()
                action.click()
                expect(onboarding.locator("output")).to_contain_text(
                    "awaiting_identity_check", timeout=140000
                )
                print(
                    "Signed onboarding returned both consent outcomes in the web workspace.",
                    flush=True,
                )
            browser.close()
        runtime = "target/pr-14/runtime" if os.environ.get("FASTGENTIC_MOBILE_PLATFORM") else "target/pr-11/runtime"
        for path in (
            "target/pr-12/application/application.wasm",
            "target/pr-14/onboarding/application.wasm",
            "target/pr-14/embedded-infrastructure.wasm",
            runtime + "/fastgentic-host",
            runtime + "/fastgentic-compiler",
        ):
            print(path, hashlib.sha256((root / path).read_bytes()).hexdigest())
    finally:
        server.send_signal(signal.SIGINT)
        try:
            server.wait(timeout=30)
        except subprocess.TimeoutExpired:
            os.killpg(server.pid, signal.SIGKILL)
            server.wait(timeout=5)
