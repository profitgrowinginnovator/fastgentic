// Reuse a real countersigned coordinator execution. The receiving profile is newly installed.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import { relayFundingAgreement } from "./funding-agreement.mjs";
import { withGateway } from "./browser-session.mjs";

const [source, destination] = process.argv.slice(2);
if (!source || !destination)
  throw Error(
    "Supply an accepted sale workspace and a new private funding workspace",
  );
const sale = resolve(source),
  funding = resolve(destination),
  root = mkdtempSync(join(tmpdir(), "funding-receipt-"));
try {
  symlinkSync(sale, join(root, "sale"));
  symlinkSync(funding, join(root, "funding"));
  await withGateway(funding, "buyerfunding", async (url, browser) => {
    async function login(role) {
      const page = await (await browser.newContext()).newPage();
      page.setDefaultTimeout(150000);
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(funding, "credentials", role), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      return page;
    }
    const buyer = await login("buyer"),
      lawyer = await login("buyer_firm");
    const click = (page, name) =>
      page.getByRole("button", { name, exact: true }).click();
    const breakdown = buyer.getByRole("region", { name: "Funding breakdown" });
    await click(buyer, "Read accepted offer");
    await breakdown.getByText("£625,000.00", { exact: true }).first().waitFor();
    await click(lawyer, "Read accepted offer");
    await lawyer.getByLabel("Proposed price in pounds").fill("615000.00");
    await click(lawyer, "Submit survey proposal");
    await lawyer.getByText("requires_confirmation", { exact: true }).waitFor();
    const before = await buyer.request.post(url + "/local-access-token", {
      headers: {
        Authorization:
          "Bearer " + readFileSync(join(funding, "credentials/buyer"), "utf8"),
      },
      data: {},
    });
    assert.equal(before.status(), 200);
    const denied = await buyer.request.post(
      url + "/invoke/buyerfunding.receive_agreement",
      {
        headers: {
          Authorization: "Bearer " + (await before.json()).access_token,
        },
        data: {
          case_id: "FG-CONV-001",
          revision: 2,
          price_pence: 61500000,
          execution: "arbitrary",
        },
      },
    );
    assert.equal(denied.status(), 403);
    const receipt = await relayFundingAgreement(root);
    assert.equal(receipt.revision, 2);
    assert.equal(await relayFundingAgreement(root), undefined);
    await click(buyer, "Read accepted offer");
    await breakdown.getByText("£615,000.00", { exact: true }).first().waitFor();
    const db = new DatabaseSync(
      join(funding, "buyerfunding/sql/business.sqlite"),
      { readOnly: true },
    );
    try {
      assert.deepEqual(
        db
          .prepare("SELECT execution,price_pence FROM funding_agreement")
          .all()
          .map((r) => [r.execution, r.price_pence]),
        [[receipt.execution, 61500000]],
      );
    } finally {
      db.close();
    }
    console.log(
      "Funding advanced from £625,000 to £615,000 on coordinator receipt",
      receipt.execution,
      "with one persisted row on replay. Direct buyer receipt denied.",
    );
  });
} finally {
  rmSync(root, { recursive: true, force: true });
}
