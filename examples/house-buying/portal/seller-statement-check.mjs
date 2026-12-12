// Run against an isolated coordinator with the original £625,000 offer, and a fresh seller workspace.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync, mkdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { relaySellerStatement } from "./seller-statement.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2])
  throw Error("Supply a private visitor directory with an open original offer");
const root = resolve(process.argv[2]),
  seller = join(root, "seller"),
  sale = join(root, "sale/coordinator");
const case_id = "FG-CONV-001",
  revision = 1;
const terms = {
  case_id,
  revision,
  lender: 50000000,
  buyer: 12700000,
  deposit: 6250000,
  fees: 200000,
  redemption: 40000000,
  proceeds: 22500000,
};
assert.equal(await relaySellerStatement(root), undefined);
const statement = await invokeDelivery(
  sale,
  "coordinator",
  "settlement_clerk",
  "reconcile",
  terms,
);
assert.equal(statement.proceeds, terms.proceeds);
const expected = {
  case_id,
  revision,
  price: 62500000,
  redemption: terms.redemption,
  proceeds: terms.proceeds,
};
assert.deepEqual(await relaySellerStatement(root), expected);
assert.equal(await relaySellerStatement(root), undefined);
const destination = new DatabaseSync(
  join(seller, "sellerfirm/sql/business.sqlite"),
  { readOnly: true },
);
try {
  assert.deepEqual(
    destination
      .prepare("SELECT * FROM seller_statement")
      .all()
      .map((row) => ({ ...row })),
    [expected],
  );
} finally {
  destination.close();
}
await withGateway(seller, "sellerfirm", async (url, browser) => {
  const page = await (await browser.newContext()).newPage();
  page.setDefaultTimeout(60000);
  const seed = (role) =>
    readFileSync(join(seller, "credentials", role), "utf8");
  await page.goto(url);
  await page.getByLabel("Role credential").fill(seed("seller"));
  await page.getByRole("button", { name: "Open workspace" }).click();
  await page.getByRole("button", { name: "Read latest statement" }).click();
  await page.getByRole("heading", { name: "Estimated net proceeds" }).waitFor();
  assert.deepEqual(
    await page
      .getByLabel("Seller completion statement")
      .locator("dd")
      .allTextContents(),
    ["£625,000.00", "£400,000.00", "£225,000.00"],
  );
  mkdirSync(join(root, "screenshots"), { recursive: true });
  await page.screenshot({
    path: join(root, "screenshots", "seller-net-proceeds.png"),
  });
  const post = (route, key, body) =>
    fetch(url + route, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + key,
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(30000),
    });
  const access = async (role) =>
    (await (await post("/local-access-token", seed(role), {})).json())
      .access_token;
  const denied = await post(
    "/invoke/sellerfirm.read_statement",
    await access("buyer_firm"),
    { case_id },
  );
  assert.equal(denied.status, 403);
  const write = await post(
    "/invoke/sellerfirm.receive_statement",
    await access("seller"),
    expected,
  );
  assert.ok([403, 404].includes(write.status), "Private receiver exposed");
});
console.log(
  "Signed coordinator reconciled £625,000. Seller read £225,000 estimated proceeds after £400,000 redemption. One statement after replay; buyer-firm read and seller write denied.",
);
