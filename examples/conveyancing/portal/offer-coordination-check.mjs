// Qualify circulation using a retained signed proposal and a freshly prepared coordinator.
import assert from "node:assert/strict";
import { copyFileSync, readFileSync, constants } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { relayProposal } from "./proposal-delivery.mjs";
import { estateCanCirculate } from "./estate-price-relay.mjs";
import { dispatchAgreement } from "./agreement-relay.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";
import { withGateway } from "./browser-session.mjs";
const [visitor, dest, mode] = process.argv.slice(2);
if (mode && mode !== "--resume-dispatch")
  throw Error("Unsupported qualification mode");
if (!visitor || !dest)
  throw Error(
    "Supply the visitor with a signed buyer proposal and a new coordinator workspace",
  );
const work = resolve(dest),
  sale = join(work, "sale"),
  portfolio = join(work, "portfolio"),
  dir = join(sale, "coordinator"),
  case_id = "FG-CONV-001";
if (!mode) {
  await invokeDelivery(dir, "coordinator", "estate_agent", "create_case", {
    case_id,
    title: "DEMO-0001",
    address: "18 Willow Avenue, fictional Surrey",
    price_pence: 62500000,
  });
  copyFileSync(
    join(visitor, "sale/coordinator/proposal-authority.json"),
    join(dir, "proposal-authority.json"),
    constants.COPYFILE_EXCL,
  );
  await relayProposal(join(visitor, "funding/buyerfunding"), dir);
}
const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(
    db.prepare("SELECT price_pence FROM offer WHERE status='proposed'").get()
      .price_pence,
    61500000,
  );
  if (!mode) {
    assert.equal(await estateCanCirculate(work), false);
    assert.equal(db.prepare("SELECT count(*) n FROM offer_request").get().n, 0);
    await withGateway(portfolio, "estatefirm", async (url, browser) => {
      const page = await browser.newPage();
      page.setDefaultTimeout(150000);
      const key = (role) =>
        readFileSync(join(portfolio, "credentials", role), "utf8");
      await page.goto(url);
      await page.getByLabel("Role credential").fill(key("estate_agent"));
      const button = (name) => page.getByRole("button", { name, exact: true });
      await button("Open workspace").click();
      await page.getByRole("heading", { name: "Sales portfolio" }).waitFor();
      await button("Check survey proposal").click();
      await page.getByText(/Revision 2 · £615,000.00/).waitFor();
      await button("Request both client decisions").click();
      console.log(
        await page.getByText(/Client decisions requested · local-/).innerText(),
      );
      const rejected = await page.request.post(url + "/local-access-token", {
        headers: {
          Authorization:
            "Bearer " + readFileSync(join(sale, "credentials/buyer"), "utf8"),
        },
        data: {},
      });
      assert.equal(rejected.status(), 401);
      const token = await page.request.post(url + "/local-access-token", {
        headers: {
          Authorization:
            "Bearer " + readFileSync(join(portfolio, "operator.token"), "utf8"),
        },
        data: {},
      });
      const res = await page.request.post(
        url + "/invoke/estatefirm.circulate_survey_offer",
        {
          headers: {
            Authorization: "Bearer " + (await token.json()).access_token,
          },
          data: { case_id, revision: 2, price_pence: 61500000 },
        },
      );
      assert.equal(res.status(), 403);
    });
  }
  assert.equal(await estateCanCirculate(work), true);
  for (let attempt = 0; attempt < 4; attempt++) {
    if (
      db
        .prepare(
          "SELECT 1 FROM offer_request WHERE role='buyer' AND price_pence=61500000 AND closed=0",
        )
        .get()
    )
      break;
    await dispatchAgreement(dir);
  }
  assert.equal(
    db
      .prepare(
        "SELECT count(*) n FROM offer_request WHERE role='buyer' AND price_pence=61500000 AND closed=0",
      )
      .get().n,
    1,
  );
  assert.equal(
    db.prepare("SELECT price_pence FROM offer WHERE status='accepted'").get()
      .price_pence,
    62500000,
  );
  console.log(
    "Estate agent circulated revision 2. Buyer denied direct circulation. The buyer consent request opened and the accepted offer remained £625,000.",
  );
} finally {
  db.close();
}
