import plans from "./house-record-plan.cjs";
// Synthetic upstream legal clearance and agreed-price delivery. Only the
// signed funding flow can write a confirmation in this scenario.
import { attestations } from "./record-attestations.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
const funding = new URL("../../examples/house-buying/buyerfunding/", import.meta.url);
const read = (file) => readFileSync(new URL(file, funding), "utf8");

export function specialistWrite(db) {
  const plan = JSON.parse(read("attestations.json"));
  const app = JSON.parse(read("application.json"));
  const [write] = attestations(app.capabilities, plan).get(plan.include);
  assert.equal(app.capabilities[plan.include].config.statements[0].id, write.id);
  return db.prepare(write.sql);
}

export async function verifySources({
  browser,
  project,
  url,
  invitations,
  out,
  db,
}) {
  const hash = (value) => createHash("sha256").update(value).digest("hex");
  const firm = new DatabaseSync(join(project, "buyer-records/business.sqlite"));
  const cid = "CASE-01";
  const ready = () =>
    firm.prepare(plans.lookup(funding,"statements/buyer_readiness_receipt")).get(cid, 2);
  try {
    assert.equal(ready().status, "blocked");
    const deal = db
      .prepare("SELECT revision,price_pence FROM active_deal WHERE case_id=?")
      .get(cid);
    assert.equal(deal.revision, 2);
    assert.equal(
      firm
        .prepare(
          "SELECT evidence FROM funding_assignment WHERE case_id=? AND source='gift'",
        )
        .get(cid).evidence,
      hash("synthetic:gift"),
    );
    assert.equal(
      firm
        .prepare(
          "UPDATE offer SET status='accepted' WHERE case_id=? AND revision=? AND price_pence=? AND status='proposed'",
        )
        .run(cid, deal.revision, deal.price_pence).changes,
      1,
    );
    assert.equal(
      firm
        .prepare(
          "SELECT count(*) AS n FROM funding_due WHERE case_id=? AND source='gift'",
        )
        .get(cid).n,
      0,
    );
    for (const [index, source] of ["mortgage", "savings", "gift"].entries()) {
      if (source === "gift") {
        assert.equal(ready().status, "blocked");
        assert.equal(
          specialistWrite(firm).run(
            cid,
            2,
            "gifted_deposit",
            1,
            hash("synthetic:gift"),
            hash("synthetic:independent-review"),
          ).changes,
          1,
        );
      }
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
      });
      const page = await context.newPage();
      page.setDefaultTimeout(45000);
      const button = (name) => page.getByRole("button", { name, exact: true });
      try {
        await page.goto(url);
        await page.getByLabel("Invite code", { exact: true }).fill(invitations.buyer_conveyancer);
        await button("Open workspace").click();
        await button("Review funding evidence").waitFor();
        await page.waitForLoadState("networkidle");
        await button("Review funding evidence").click();
        const digest = hash("synthetic:" + source);
        await page.getByText(new RegExp("SHA-256 " + digest)).waitFor();
        await button("Confirm funding evidence").waitFor();
        await page.screenshot({ path: join(out, source + ".png") });
        await button("Confirm funding evidence").click();
        await page
          .getByText("Funding evidence confirmed", { exact: true })
          .waitFor();
        await page.getByText(digest, { exact: true }).waitFor();
        assert.equal(ready().verified_sources, index + 1);
        assert.equal(
          firm
            .prepare(
              "SELECT actor FROM funding_decision WHERE case_id=? AND revision=2 AND evidence=?",
            )
            .get(cid, digest).actor,
          "buyer_conveyancer",
        );
        await button("Back to case").click();
        await page.getByText("Case overview", { exact: true }).waitFor();
        await page.waitForLoadState("networkidle");
        if (source !== "mortgage")
          assert.equal(await button("Review funding evidence").count(), 0);
        console.log("Private source verified", source);
      } catch (e) {
        console.error(
          source,
          (await page.locator("body").innerText()).slice(-530),
        );
        throw e;
      } finally {
        await context.close();
      }
    }
    assert.equal(ready().status, "ready");
    assert.equal(ready().price_pence, deal.price_pence);
    assert.equal(ready().verified_sources, 3);
    assert.equal(
      firm
        .prepare(
          "SELECT sum(amount_pence) AS funds FROM funding_evidence WHERE case_id=? AND revision=? AND evidence IS NOT NULL",
        )
        .get(cid, deal.revision).funds,
      deal.price_pence,
    );
    assert.equal(
      db
        .prepare(
          "SELECT count(*) AS n FROM sqlite_master WHERE name='funding_evidence'",
        )
        .get().n,
      0,
    );
  } finally {
    firm.close();
  }
}
