import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2])
  throw Error(
    "Supply a fresh private funding profile with funding_officer credentials",
  );
const work = resolve(process.argv[2]);
const revised = process.argv[3] === "--revised";
if (process.argv[3] && !revised)
  throw Error("Expected --revised for the accepted survey price");
const revision = revised ? 2 : 1;
await withGateway(work, "buyerfunding", async (url, browser) => {
  const page = await (await browser.newContext()).newPage();
  page.setDefaultTimeout(150000);
  const key = (role) => readFileSync(join(work, "credentials", role), "utf8");
  await page.goto(url);
  await page.getByLabel("Role credential").fill(key("funding_officer"));
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  await click("Open workspace");
  await click("Read accepted offer");
  await page
    .getByRole("combobox", { name: "Funding source", exact: true })
    .selectOption("mortgage");
  const path = (id) =>
    fileURLToPath(
      new URL("../knowledge/documents/" + id + ".md", import.meta.url),
    );
  await page.getByLabel("Confirmed amount in pounds").fill("500000.00");
  await page
    .getByLabel("Funding source document")
    .setInputFiles(path(revised ? "mortgage" : "mortgage-revised"));
  await click("Confirm funding source");
  await page
    .getByRole("alert")
    .filter({ hasText: "Could not confirm this source" })
    .waitFor();
  for (const [source, amount] of [
    ["mortgage", "500000"],
    ["gift", "25000"],
    ["savings", revised ? "90000" : "100000"],
  ]) {
    await page
      .getByRole("combobox", { name: "Funding source", exact: true })
      .selectOption(source);
    await page.getByLabel("Confirmed amount in pounds").fill(amount);
    await page
      .getByLabel("Funding source document")
      .setInputFiles(
        path(revised && source !== "gift" ? source + "-revised" : source),
      );
    await click("Confirm funding source");
    await page
      .getByRole("status")
      .filter({ hasText: /Funding source confirmed · (?:local|resident)-[0-9]+-[0-9]+/ })
      .waitFor();
  }
  await click("Read accepted offer");
  const region = page.getByRole("region", {
    name: "Private buyer-firm clearance",
  });
  await region.waitFor();
  assert.deepEqual(await region.locator("dd").allTextContents(), [
    "blocked",
    "3",
    "0",
    "3",
  ]);
  const session = await page.request.post(url + "/local-access-token", {
    headers: { Authorization: "Bearer " + key("buyer") },
    data: {},
  });
  assert.equal(session.status(), 200);
  const denied = await page.request.post(
    url + "/invoke/buyerfunding.confirm_source",
    {
      headers: {
        Authorization: "Bearer " + (await session.json()).access_token,
      },
      data: {
        case_id: "FG-CONV-001",
        revision,
        source: "mortgage",
        amount_pence: 50000000,
        evidence: "a".repeat(64),
      },
    },
  );
  assert.equal(denied.status(), 403);
  const db = new DatabaseSync(join(work, "buyerfunding/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db
        .prepare(
          "SELECT count(*) n FROM funding_evidence JOIN funding_source_document USING(case_id,revision,source,amount_pence) WHERE revision=? AND evidence=digest",
        )
        .get(revision).n,
      3,
    );
    console.log(
      `Funding officer confirmed three document digests for revision ${revision}. Wrong revision rejected, buyer denied and three human reviews still outstanding.`,
    );
  } finally {
    db.close();
  }
});
