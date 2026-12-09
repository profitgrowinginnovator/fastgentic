"""Run on a fresh local centre. Set PLAYWRIGHT_CHANNEL=chrome to use installed Chrome."""
import os
import re
from pathlib import Path
import sqlite3
import sys
from playwright.sync_api import sync_playwright, expect

session = Path(sys.argv[1]) if len(sys.argv) >= 2 else Path("target/pr-16/session")
with sync_playwright() as playwright:
    browser = playwright.chromium.launch(channel=os.environ.get("PLAYWRIGHT_CHANNEL"))
    page = browser.new_page()
    page.set_default_timeout(360000)
    expect.set_options(timeout=360000)
    page.goto("http://127.0.0.1:49316")
    expect(page.get_by_role("status")).to_have_text(
        re.compile(r"Ready to open|TASK_STATE_")
    )
    task = page.locator("#task")
    for preset, option, decision in [
        ("approval", "flight-1930", "approve"),
        ("rail", "train-1840", None),
        ("reject", "flight-1930", "reject"),
        ("specialist", None, None),
        ("sold", "flight-1930", "approve"),
    ]:
        if sys.argv[2:] and preset not in sys.argv[2:]:
            continue
        opener = page.get_by_role("button", name="Open a disruption case")
        if opener.is_visible():
            page.get_by_label("Scenario").select_option(preset)
            message = page.locator("#message").input_value()
            opener.click()
        else:
            message = page.locator("#record dd").nth(3).inner_text()
        expected = (
            "specialist_decision" if preset == "specialist" else "traveller_decision"
        )
        expect(task).to_have_text(expected)
        expect(page.locator("#record")).to_contain_text(message)
        case = page.locator("#record dd").first.inner_text()

        def ledger():
            with sqlite3.connect(
                session.joinpath("bookings.sqlite").resolve().as_uri() + "?mode=ro",
                uri=True,
            ) as db:
                return db.execute(
                    "SELECT option FROM bookings WHERE case_id=?", (case,)
                ).fetchall()

        assert ledger() == []
        if preset == "specialist":
            page.get_by_label("Synthetic identity").select_option("specialist")
            page.get_by_role("button", name="close", exact=True).click()
        else:
            page.get_by_label("Synthetic identity").select_option("traveller")
            page.get_by_role("button", name=option, exact=True).click()
            if decision:
                expect(task).to_have_text("manager_decision")
                assert ledger() == []
                page.reload()
                expect(task).to_have_text("manager_decision")
                page.get_by_label("Synthetic identity").select_option("manager")
                page.get_by_role("button", name=decision, exact=True).click()
            if preset in ("reject", "sold"):
                expect(task).to_have_text("replacement_decision")
                assert ledger() == []
                expect(page.locator("#history")).to_contain_text(
                    "rejected" if preset == "reject" else "booking_failed"
                )
                page.get_by_label("Synthetic identity").select_option("traveller")
                page.get_by_role("button", name="train-1840", exact=True).click()
        expect(page.get_by_role("status")).to_contain_text("TASK_STATE_COMPLETED")
        assert ledger() == (
            []
            if preset == "specialist"
            else [("flight-1930" if preset == "approval" else "train-1840",)]
        )
        if preset == "approval":
            page.locator("#developer > summary").click()
            expect(page.locator("#effects")).to_contain_text("book_option")
            expect(page.locator("#policy")).to_contain_text("TRAVEL")
            page.screenshot(
                path=str(session / "completed-approval.png"), full_page=True
            )
        print("Passed", preset, case, ledger(), flush=True)
    browser.close()
