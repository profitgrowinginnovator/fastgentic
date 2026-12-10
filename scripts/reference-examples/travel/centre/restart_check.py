"""Own and restart a real local centre between traveller choice and manager approval."""
from contextlib import contextmanager
import os
from pathlib import Path
import signal
import sqlite3
import subprocess
import sys
import time
from urllib.request import urlopen
from urllib.error import URLError

from playwright.sync_api import expect, sync_playwright

root = Path(__file__).resolve().parents[4]
session = Path(sys.argv[1]).resolve()
session.mkdir(mode=0o700, parents=True, exist_ok=True)
url = "http://127.0.0.1:49316"


@contextmanager
def serve():
    with (session / "restart-console.log").open("a") as log:
        proc = subprocess.Popen(
            [sys.executable, Path(__file__).with_name("server.py"), session], stdout=log, stderr=log
        )
        try:
            for _ in range(300):
                if proc.poll() is not None:
                    raise RuntimeError(
                        "Demo exited during startup; see restart-console.log"
                    )
                try:
                    with urlopen(url, timeout=2) as response:
                        if response.status == 200:
                            break
                except (URLError, TimeoutError):
                    time.sleep(1)
            else:
                raise TimeoutError("Demo did not become ready")
            yield
        finally:
            if proc.poll() is None:
                proc.send_signal(signal.SIGINT)
                proc.wait(40)


def ledger(case):
    with sqlite3.connect(
        (session / "bookings.sqlite").as_uri() + "?mode=ro", uri=True
    ) as db:
        return db.execute(
            "SELECT option FROM bookings WHERE case_id=?", (case,)
        ).fetchall()


with sync_playwright() as p:
    browser = p.chromium.launch(channel=os.environ.get("PLAYWRIGHT_CHANNEL"))
    page = browser.new_page()
    page.set_default_timeout(360000)
    expect.set_options(timeout=360000)
    with serve():
        page.goto(url)
        page.get_by_role("button", name="Open a disruption case").click()
        expect(page.locator("#activity")).to_be_visible()
        expect(page.locator("#transitions li").first).to_contain_text("Revision")
        expect(page.locator("#task")).to_have_text("traveller_decision")
        page.get_by_role("button", name="flight-1930", exact=True).click()
        expect(page.locator("#task")).to_have_text("manager_decision")
        before = page.locator("#record").inner_text()
        history = page.locator("#history").inner_text()
        case = page.locator("#record dd").first.inner_text()
        assert not ledger(case)
    with serve():
        page.reload()
        expect(page.locator("#task")).to_have_text("manager_decision")
        assert (
            before == page.locator("#record").inner_text()
            and history == page.locator("#history").inner_text()
        )
        page.get_by_label("Synthetic identity").select_option("manager")
        page.get_by_role("button", name="approve", exact=True).click()
        expect(page.get_by_role("status")).to_contain_text("TASK_STATE_COMPLETED")
        assert ledger(case) == [("flight-1930",)]
        page.locator("#developer > summary").click()
        expect(page.locator("#effects")).to_contain_text("book_option")
        page.screenshot(path=str(session / "restarted-approval.png"), full_page=True)
        print(
            "Browser restored the same case, task and history after backend restart and confirmed exactly one flight reservation.",
            flush=True,
        )
    browser.close()
