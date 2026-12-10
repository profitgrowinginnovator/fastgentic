// Keep the five sale sessions open while the buyer hands evidence to their firm.
import assert from "node:assert/strict";
import { readFileSync, renameSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";

export async function checkVisitorIntake(browser, urls, work) {
  const pages = new Map();
  const addresses = new Map(urls);
  const contexts = new Map();
  const button = (page, name) =>
    page.getByRole("button", { name, exact: true });
  const credential = (folder, role) =>
    readFileSync(join(work, folder, "credentials", role), "utf8");
  async function login(role, folder, label) {
    const page = await contexts.get(role).newPage();
    page.setDefaultTimeout(150000);
    await page.goto(addresses.get(label));
    await page.getByLabel("Role credential").fill(credential(folder, role));
    await button(page, "Open workspace").click();
    await button(page, "Sign out").waitFor();
    return page;
  }
  for (const role of [
    "estate_agent",
    "buyer",
    "seller",
    "buyer_firm",
    "seller_firm",
  ]) {
    contexts.set(role, await browser.newContext());
    pages.set(role, await login(role, "sale", "Sale and dates"));
  }
  await button(pages.get("estate_agent"), "Record accepted offer").click();
  for (const [role, page] of pages) {
    if (role !== "estate_agent") await button(page, "Refresh case").click();
    await page.getByText("£625,000.00", { exact: true }).waitFor();
    if (role === "buyer" || role === "seller")
      await page.getByLabel("Earliest available case day").waitFor();
    console.log(
      role,
      "opened the shared sale",
      await page.locator("main code").innerText(),
    );
  }
  for (const [role, earliest, latest] of [
    ["buyer", 30, 32],
    ["seller", 32, 35],
  ]) {
    const page = pages.get(role);
    await page.getByLabel("Earliest available case day").fill(String(earliest));
    await page.getByLabel("Latest available case day").fill(String(latest));
    await page
      .getByLabel("Client instruction key")
      .setInputFiles(join(work, "sale/credentials", role + ".pk8"));
    await button(page, "Sign client instructions").click();
    const pending = page.waitForEvent("download");
    await page
      .getByRole("link", { name: "Download signed instructions" })
      .click();
    const file = await pending;
    assert.equal(file.suggestedFilename(), role + "-instruction.json");
    const dest = join(work, "instructions", file.suggestedFilename());
    await file.saveAs(dest + ".pending");
    renameSync(dest + ".pending", dest);
  }
  const buyer = await login("buyer", "funding", "Funding and gifts");
  const lawyer = await login("buyer_firm", "funding", "Funding and gifts");
  await button(buyer, "Read accepted offer").click();
  await buyer
    .getByLabel("Fictional gift declaration")
    .setInputFiles(
      fileURLToPath(new URL("../knowledge/documents/gift.md", import.meta.url)),
    );
  await button(buyer, "Submit gift evidence").click();
  const upload = await buyer.locator("samp").innerText();
  await button(lawyer, "Refresh gift inbox").click();
  await button(lawyer, "Claim declaration review").click();
  await lawyer
    .getByText("Claimed review · revision 1", { exact: true })
    .waitFor();
  const task = await lawyer.locator("samp").innerText();
  const rejected = await contexts
    .get("seller")
    .request.post(addresses.get("Funding and gifts") + "/local-access-token", {
      headers: { Authorization: "Bearer " + credential("sale", "seller") },
      data: {},
      timeout: 30000,
    });
  assert.equal(rejected.status(), 401);
  const db = new DatabaseSync(
    join(work, "funding/buyerfunding/state/executions.sqlite"),
    { readOnly: true },
  );
  try {
    const result = JSON.parse(
      db.prepare("SELECT record FROM executions WHERE id=?").get(upload).record,
    );
    assert.equal(result.route, "upload_gift");
    assert.equal(result.status, "completed");
    assert.equal(JSON.parse(result.output_json).task, task);
  } finally {
    db.close();
  }
  const sale = new DatabaseSync(
    join(work, "sale/coordinator/sql/business.sqlite"),
    { readOnly: true },
  );
  try {
    const query = sale.prepare(
      "SELECT role,earliest,latest FROM participant WHERE case_id=? ORDER BY role",
    );
    const deadline = Date.now() + 120000;
    let rows;
    do {
      rows = query.all("FG-CONV-001");
      if (rows.length === 2) break;
      await delay(500);
    } while (Date.now() < deadline);
    assert.deepEqual(
      rows.map((row) => [row.role, row.earliest, row.latest]),
      [
        ["buyer", 30, 32],
        ["seller", 32, 35],
      ],
    );
    console.log(
      "Both independently downloaded client instructions delivered by the visitor launcher.",
    );
  } finally {
    sale.close();
  }
  console.log(
    "Private gift execution",
    upload,
    "produced the claimed task",
    task,
    "and seller access was rejected.",
  );
}
