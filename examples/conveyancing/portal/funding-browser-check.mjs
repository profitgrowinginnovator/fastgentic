import assert from "node:assert/strict";
import { readFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2]) throw Error("Supply the prepared funding workspace");
const work = resolve(process.argv[2]);
const shots = join(work, "screenshots");
mkdirSync(shots, { recursive: true });
async function login(browser, url, role) {
  const context = await browser.newContext();
  const page = await context.newPage();
  page.setDefaultTimeout(90000);
  await page.goto(url);
  await page
    .getByLabel("Role credential")
    .fill(readFileSync(join(work, "credentials", role), "utf8"));
  await page.getByRole("button", { name: "Open workspace" }).click();
  await page.getByRole("heading", { name: "Buyer funding" }).waitFor();
  return page;
}
const click = (page, name) =>
  page.getByRole("button", { name, exact: true }).click();
await withGateway(work, "buyerfunding", async (url, browser) => {
  const buyer = await login(browser, url, "buyer");
  await click(buyer, "Read accepted offer");
  await buyer.getByText("accepted", { exact: true }).waitFor();
  assert.equal(
    await buyer.getByRole("button", { name: "Submit survey proposal" }).count(),
    0,
  );
  const credential = readFileSync(join(work, "credentials", "buyer"), "utf8");
  const post = (path, key, data) =>
    fetch(url + path, {
      method: "POST",
      headers: {
        Authorization: "Bearer " + key,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(data),
      signal: AbortSignal.timeout(15000),
    });
  const exchange = await post("/local-access-token", credential, {});
  assert.equal(exchange.status, 200);
  const { access_token } = await exchange.json();
  const denied = await post(
    "/invoke/buyerfunding.offer_propose_revision",
    access_token,
    { case_id: "FG-CONV-001", revision: 1, price_pence: 60000000 },
  );
  assert.equal(denied.status, 403);
  console.log("Direct buyer proposal denied", denied.status);
  const legal = await login(browser, url, "buyer_firm");
  await click(legal, "Read accepted offer");
  await legal.getByLabel("Proposed price in pounds").fill("615000.00");
  await click(legal, "Submit survey proposal");
  await legal.getByText("requires_confirmation", { exact: true }).waitFor();
  console.log("Proposed revision", await legal.locator("code").innerText());
});
await withGateway(work, "buyerfunding", async (url, browser) => {
  const buyer = await login(browser, url, "buyer");
  await click(buyer, "Read survey proposal");
  await buyer.getByText("proposed", { exact: true }).waitFor();
  assert.equal(
    await buyer.getByText("£615,000.00", { exact: true }).count(),
    2,
  );
  console.log(
    "Buyer reopened proposal after gateway restart",
    await buyer.locator("code").innerText(),
  );
  await buyer.screenshot({ path: join(shots, "buyer-funding.png") });
  await click(buyer, "Read accepted offer");
  await buyer.getByText("accepted", { exact: true }).waitFor();
  const db = new DatabaseSync(join(work, "buyerfunding/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.deepEqual(
      db
        .prepare(
          "SELECT revision,price_pence,status FROM offer ORDER BY revision",
        )
        .all()
        .map((r) => Object.values(r)),
      [
        [1, 62500000, "accepted"],
        [2, 61500000, "proposed"],
      ],
    );
  } finally {
    db.close();
  }
});
