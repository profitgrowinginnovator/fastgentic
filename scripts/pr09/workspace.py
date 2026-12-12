"""Exercise the signed JSON-render case catalogue in a sandboxed Chromium iframe."""
import json
from pathlib import Path


def save_draft(root, definition, view, commit):
    from playwright.sync_api import sync_playwright

    files = root / "examples/house-buying/workspace"
    catalogue = definition["ui"]["review"]
    assets = {n: (files / n).read_text() for n in catalogue["resources"]}
    chrome = next((root / "target/pr-08/browsers").rglob("chrome-headless-shell"))
    html = '<div id="case"></div><script type="module">import {mountCase} from "/host.js";window.mount=(c,a)=>mountCase(document.querySelector("#case"),c,a,window.readView,window.commitAction);</script>'
    with sync_playwright() as api:
        browser = api.chromium.launch(executable_path=str(chrome), headless=True)
        try:
            page = browser.new_page()
            page.route(
                "http://127.0.0.1:49009/**",
                lambda route: route.fulfill(
                    content_type="text/javascript"
                    if route.request.url.endswith("/host.js")
                    else "text/html",
                    body=(files / "host.js").read_text()
                    if route.request.url.endswith("/host.js")
                    else html,
                ),
            )
            page.expose_function("readView", view)
            page.expose_function("commitAction", commit)
            page.goto("http://127.0.0.1:49009/")
            page.wait_for_function("typeof window.mount === 'function'")
            page.evaluate(
                "([c,a]) => window.mount(c,a).then(()=>true)", [catalogue, assets]
            )
            frame = page.frame_locator("iframe")
            frame.get_by_label("Review findings").fill(
                "Inspection period amended in the synthetic contract."
            )
            frame.get_by_label("Outstanding enquiries (one per line)").fill(
                "Has the seller confirmed the amended period?"
            )
            frame.get_by_role("button", name="Save draft").click()
            frame.get_by_text("Action recorded.").wait_for(timeout=120000)
            assert page.locator("iframe").get_attribute("sandbox") == "allow-scripts"
            print("workspace", browser.version, "draft persisted", flush=True)
        finally:
            browser.close()
