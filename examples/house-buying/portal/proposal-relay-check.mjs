// Run once after estate intake on a paired visitor with the original accepted offer.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { createRequire } from "node:module";
import { DatabaseSync } from "node:sqlite";
if (!process.argv[2])
  throw Error("Supply a paired visitor after estate intake");
const root = resolve(process.argv[2]);
const { chromium } = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
)("playwright");
const worker = spawn(process.execPath, [join(root, "serve.mjs")], {
  stdio: ["ignore", "pipe", "inherit"],
});
const exit = once(worker, "exit");
const watchdog = setTimeout(() => worker.kill("SIGTERM"), 120000);
const store = new DatabaseSync(
  join(root, "sale/coordinator/sql/business.sqlite"),
  { readOnly: true },
);
let browser;
try {
  const offers = () =>
    store
      .prepare(
        "SELECT revision,status,price_pence FROM offer ORDER BY revision",
      )
      .all()
      .map((r) => ({ ...r }));
  const accepted = { revision: 1, status: "accepted", price_pence: 62500000 };
  assert.deepEqual(offers(), [accepted]);
  const lines = createInterface({ input: worker.stdout });
  let url;
  for await (const line of lines) {
    const match = /^Funding and gifts (http:\/\/127\.0\.0\.1:\d+)$/.exec(line);
    if (match) {
      url = match[1];
      break;
    }
  }
  assert.ok(url);
  browser = await chromium.launch(
    process.env.PLAYWRIGHT_CHANNEL
      ? { channel: process.env.PLAYWRIGHT_CHANNEL }
      : {},
  );
  const page = await browser.newPage();
  page.setDefaultTimeout(60000);
  await page.goto(url);
  await page
    .getByLabel("Role credential")
    .fill(readFileSync(join(root, "funding/credentials/buyer_firm"), "utf8"));
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  await click("Open workspace");
  await click("Read accepted offer");
  await page.getByLabel("Proposed price in pounds").fill("615000");
  await click("Submit survey proposal");
  const receipt = await page.locator("samp").innerText();
  assert.match(receipt, /^local-/);
  const deadline = Date.now() + 60000;
  while (offers().length === 1 && Date.now() < deadline) await delay(250);
  assert.deepEqual(offers(), [
    accepted,
    { revision: 2, status: "proposed", price_pence: 61500000 },
  ]);
  console.log(
    "Browser proposal",
    receipt,
    "delivered automatically",
    JSON.stringify(offers()),
  );
} finally {
  clearTimeout(watchdog);
  store.close();
  if (browser) await browser.close();
  if (worker.exitCode === null && worker.signalCode === null)
    worker.kill("SIGTERM");
  const kill = setTimeout(() => worker.kill("SIGKILL"), 10000);
  try {
    await exit;
  } finally {
    clearTimeout(kill);
  }
}
