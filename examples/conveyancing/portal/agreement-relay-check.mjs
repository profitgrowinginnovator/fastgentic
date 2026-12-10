// Both actors use the bundled visitor. Restart it after the first signature.
import assert from "node:assert/strict";
import { once } from "node:events";
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { createRequire } from "node:module";
import { setTimeout as delay } from "node:timers/promises";
import { DatabaseSync } from "node:sqlite";
if (!process.argv[2])
  throw Error("Supply a paired visitor with a pending £615,000 proposal.");
const root = resolve(process.argv[2]);
const db = new DatabaseSync(
  join(root, "sale/coordinator/sql/business.sqlite"),
  { readOnly: true },
);
const { chromium } = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
)("playwright");
const browser = await chromium.launch(
  process.env.PLAYWRIGHT_CHANNEL
    ? { channel: process.env.PLAYWRIGHT_CHANNEL }
    : {},
);
const accepted = () =>
  db.prepare("SELECT price_pence FROM offer WHERE status='accepted'").get()
    ?.price_pence;
async function until(check) {
  const until = Date.now() + 90000;
  while (!check()) {
    if (Date.now() >= until)
      throw Error("Timed out waiting for signed agreement transition");
    await delay(500);
  }
}
try {
  assert.equal(accepted(), 62500000);
  const resume = process.argv[3] === "--resume-after-buyer";
  if (resume)
    assert.ok(
      db
        .prepare(
          "SELECT 1 FROM offer_request JOIN offer_response USING(execution,revision) WHERE role='buyer' AND outcome='delivered'",
        )
        .get(),
    );
  for (const role of resume ? ["seller"] : ["buyer", "seller"]) {
    const worker = spawn(process.execPath, [join(root, "serve.mjs")], {
      stdio: ["ignore", "pipe", "inherit"],
    });
    const exit = once(worker, "exit");
    const timer = setTimeout(() => worker.kill("SIGTERM"), 180000);
    const ctx = await browser.newContext();
    try {
      let url;
      for await (const line of createInterface({ input: worker.stdout })) {
        const match = /^Sale and dates (http:\/\/127\.0\.0\.1:\d+)$/.exec(line);
        if (match) {
          url = match[1];
          break;
        }
      }
      assert.ok(url);
      await until(() =>
        db
          .prepare("SELECT 1 FROM offer_request WHERE role=? AND closed=0")
          .get(role),
      );
      const page = await ctx.newPage();
      page.setDefaultTimeout(60000);
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(root, "sale/credentials", role), "utf8"));
      const click = (name) =>
        page.getByRole("button", { name, exact: true }).click();
      await click("Open workspace");
      await click("Refresh case");
      await click("Check proposed price");
      await page.getByText("£615,000.00", { exact: true }).waitFor();
      await page
        .getByLabel("Personal signing key")
        .setInputFiles(join(root, "sale/credentials", role + ".pk8"));
      await click("Sign acceptance");
      await page.getByText(/Signed instruction queued/).waitFor();
      await until(() =>
        db
          .prepare(
            "SELECT 1 FROM offer_response JOIN offer_request USING(execution,revision) WHERE role=? AND outcome='delivered'",
          )
          .get(role),
      );
      page.on("response", (r) => {
        if (r.status() >= 400)
          console.log("Receipt lookup", new URL(r.url()).pathname, r.status());
      });
      await click("Check instruction delivery");
      await page
        .getByText("Delivery status · delivered", { exact: true })
        .waitFor();
      if (role === "buyer") assert.equal(accepted(), 62500000);
      else await until(() => accepted() === 61500000);
      console.log(
        role,
        "signed; authoritative accepted price in pence",
        accepted(),
      );
    } finally {
      clearTimeout(timer);
      await ctx.close();
      if (worker.exitCode === null && worker.signalCode === null)
        worker.kill("SIGTERM");
      const kill = setTimeout(() => worker.kill("SIGKILL"), 15000);
      try {
        await exit;
      } finally {
        clearTimeout(kill);
      }
    }
  }
  assert.equal(
    db
      .prepare("SELECT count(*) n FROM case_event WHERE event='offer_accepted'")
      .get().n,
    1,
  );
  console.log(
    "One acceptance transition after restart and two independently delivered signatures",
  );
} finally {
  await browser.close();
  db.close();
}
