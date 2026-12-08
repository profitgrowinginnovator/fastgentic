"""Exercise the native starter on Chromium using explicitly simulated platform controls."""
import os
from pathlib import Path
import selectors
import signal
import subprocess
import tempfile

from playwright.sync_api import expect, sync_playwright

root = Path(__file__).resolve().parents[2]
with tempfile.TemporaryDirectory() as scratch:
    work = Path(scratch)
    subprocess.run(
        ["node", root / "sdk/tests/mobile-simulation.cjs", work], check=True, timeout=60
    )
    token = work / "token"
    server = subprocess.Popen(
        [
            "python3",
            root / "scripts/pr14/demo.py",
            "--web-assets",
            work,
            "--token-file",
            token,
        ],
        stdout=subprocess.PIPE,
        text=True,
        start_new_session=True,
    )
    try:
        with selectors.DefaultSelector() as s:
            s.register(server.stdout, selectors.EVENT_READ)
            assert s.select(timeout=60)
            assert server.stdout.readline().strip() == "http://127.0.0.1:49414"
        with sync_playwright() as pw:
            browser = pw.chromium.launch()
            page = browser.new_page(
                viewport={"width": 390, "height": 844}, has_touch=True
            )
            page.goto("http://127.0.0.1:49414")
            page.get_by_label("Local access token").fill(token.read_text())
            with page.expect_response(
                lambda r: r.url.endswith("/invoke/network.topology")
            ) as sent:
                page.get_by_role("button", name="Read topology record").tap()
            assert sent.value.status == 200
            expect(page.get_by_text("field-tech", exact=False)).to_be_visible(
                timeout=90000
            )
            page.get_by_role("button", name="Record consent").tap()
            page.get_by_role("button", name="Record onboarding").tap()
            expect(
                page.get_by_text("awaiting_identity_check", exact=False)
            ).to_be_visible(timeout=90000)
            print(
                "Simulated native onboarding used the same signed capability as Chromium."
            )
            share = page.get_by_role("button", name="Share execution reference")
            with page.expect_response(
                lambda r: r.url.endswith("/share-reference")
            ) as shared:
                share.tap()
            assert shared.value.status == 200
            expect(page.get_by_text("Sharing cancelled", exact=True)).to_be_visible()
            assert shared.value.json() == {
                "execution": page.evaluate("window.simulatedShareReference")
            }
            print(
                "Authorised native share reference contained only the execution ID; simulated sheet dismissal passed."
            )
            picker = page.get_by_role("button", name="Select reviewed document")
            assert page.evaluate("window.simulatedOpenCount") == 0
            page.evaluate("window.simulatedPickerDecision='deny'")
            picker.tap()
            expect(page.get_by_text("Permission denied", exact=True)).to_be_visible()
            assert page.evaluate("window.simulatedOpenCount") == 0
            page.evaluate("window.simulatedPickerDecision='cancel'")
            picker.tap()
            expect(page.get_by_text("Selection cancelled", exact=True)).to_be_visible()
            assert page.evaluate("window.simulatedOpenCount") == 1
            print(
                "Simulated permission denial did not open the picker; explicit cancellation opened it once."
            )
            page.reload()
            expect(page.get_by_label("Local access token")).to_have_value("")
            saved = page.evaluate('sessionStorage.getItem("synthetic/noc/execution")')
            assert saved and saved.startswith("local-")
            page.get_by_label("Local access token").fill(token.read_text())
            with page.expect_response(lambda r: r.url.endswith("/snapshot")) as resumed:
                page.get_by_role("button", name="Restore previous execution").tap()
            assert resumed.value.json()["execution"] == saved
            expect(page.get_by_text("field-tech", exact=False)).to_be_visible()
            print(
                "Simulated process reload retained only the execution ID; reauthentication retrieved the same signed snapshot."
            )
            browser.close()
        print(
            "PASS simulated mobile form: native starter + real SDK + signed topology; touch submission returned field-tech; full reload cleared token. Browser DOM controls only. No iOS/Android runtime or sensors."
        )
    finally:
        server.send_signal(signal.SIGINT)
        try:
            server.wait(timeout=20)
        except subprocess.TimeoutExpired:
            os.killpg(server.pid, signal.SIGKILL)
            server.wait(timeout=5)
