// Verify presenter controls against real browser requests and a local disposable HTTP service.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createRequire } from "node:module";
import { setTimeout as delay } from "node:timers/promises";
import { write } from "../travel/runtime.mjs";
import { attachAutoplay } from "./autoplay.mjs";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "fg-autoplay-"));
let calls = 0,
  browser;
const server = createServer((req, res) => {
  if (req.method === "POST") calls++;
  res.setHeader(
    "content-type",
    req.method === "POST" ? "application/json" : "text/html",
  );
  res.end(
    req.method === "POST"
      ? "{}"
      : "<!doctype html><title>Synthetic control qualification</title>",
  );
});
try {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  process.env.FASTGENTIC_AUTOPLAY_CONTROL = join(dir, "control.json");
  write(process.env.FASTGENTIC_AUTOPLAY_CONTROL, {
    schema_version: 1,
    source: "synthetic-participants",
    paused: true,
    deadline: Date.now() + 60000,
  });
  browser = await sdk("playwright").chromium.launch({ headless: true });
  await attachAutoplay(browser);
  const context = await browser.newContext(),
    page = await context.newPage();
  await page.goto("http://127.0.0.1:" + server.address().port);
  const pending = page.evaluate(() =>
    fetch("/invoke/example", { method: "POST" }).then((r) => r.status),
  );
  await delay(300);
  assert.equal(calls, 0);
  await page.evaluate(() => window.fastgenticDemoControl("resume"));
  assert.equal(await pending, 200);
  assert.equal(calls, 1);
  write(process.env.FASTGENTIC_AUTOPLAY_CONTROL, {
    schema_version: 1,
    source: "synthetic-participants",
    paused: false,
    pause_before: ["/resume"],
    deadline: Date.now() + 60000,
  });
  const configured = page.evaluate(() =>
    fetch("/resume", { method: "POST" }).then((r) => r.status),
  );
  await delay(200);
  assert.equal(calls, 1);
  assert.equal(
    (await page.evaluate(() => window.fastgenticDemoControl("status"))).paused,
    true,
  );
  await page.evaluate(() => window.fastgenticDemoControl("resume"));
  assert.equal(await configured, 200);
  assert.equal(calls, 2);
  const takeover = await page.evaluate(() =>
    window.fastgenticDemoControl("takeover"),
  );
  assert.equal(takeover.paused, true);
  const stopped = page
    .evaluate(() => fetch("/resume", { method: "POST" }))
    .catch(() => {});
  await delay(200);
  assert.equal(calls, 2);
  await context.close();
  await stopped;
  console.log(
    JSON.stringify({
      result: "passed",
      paused_requests: 0,
      resumed_requests: 2,
      configured_pause_before: true,
      takeover_pauses: true,
      context_close_cancels: true,
      scope:
        "presenter browser adapter; business integrations separately qualified",
    }),
  );
} finally {
  await browser?.close();
  await new Promise((r) => server.close(r));
  rmSync(dir, { recursive: true });
  delete process.env.FASTGENTIC_AUTOPLAY_CONTROL;
}
