import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync, mkdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2]) throw Error("Supply a freshly prepared seller workspace");
const dir = resolve(process.argv[2]);
await withGateway(dir, "sellerfirm", async (url, browser) => {
  const login = async (role) => {
    const context = await browser.newContext(),
      page = await context.newPage();
    page.setDefaultTimeout(60000);
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(dir, "credentials", role), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    await page.getByRole("heading", { name: "Extension enquiry" }).waitFor();
    return page;
  };
  const seller = await login("seller"),
    lawyer = await login("seller_firm"),
    other = await login("buyer_firm");
  assert.equal(await other.getByLabel("Property questionnaire").count(), 0);
  const rpc = async (path, key, data) =>
    fetch(url + path, {
      method: "POST",
      headers: {
        authorization: "Bearer " + key,
        "content-type": "application/json",
      },
      body: JSON.stringify(data),
      signal: AbortSignal.timeout(30000),
    });
  const token = async (role) =>
    (
      await (
        await rpc(
          "/local-access-token",
          readFileSync(join(dir, "credentials", role), "utf8"),
          {},
        )
      ).json()
    ).access_token;
  const input = {
    case_id: "FG-CONV-001",
    revision: 0,
    alterations: "yes",
    details: "Synthetic extension; certificate requested.",
  };
  const submit = (role, value) =>
    token(role).then((t) =>
      rpc("/invoke/sellerfirm.submit_questionnaire", t, value),
    );
  assert.equal(
    (
      await rpc(
        "/invoke/sellerfirm.read_questionnaire",
        await token("buyer_firm"),
        { case_id: input.case_id },
      )
    ).status,
    403,
  );
  assert.equal((await submit("seller_firm", input)).status, 403);
  await seller.getByRole("button", { name: "Refresh questionnaire" }).click();
  await seller.getByText("No disclosure submitted.").waitFor();
  const button = seller.getByRole("button", {
    name: "Submit property information",
  });
  assert.equal(await button.isDisabled(), true);
  await seller.getByLabel("Have alterations been made?").selectOption("yes");
  await seller.getByLabel("Property information notes").fill(input.details);
  await button.click();
  await seller.locator("dd").filter({ hasText: input.details }).waitFor();
  await seller
    .locator('[aria-label="Property questionnaire"][aria-busy="false"]')
    .waitFor();
  await lawyer.getByRole("button", { name: "Refresh questionnaire" }).click();
  await lawyer.getByText(input.details, { exact: true }).waitFor();
  assert.equal(
    await lawyer
      .getByRole("button", { name: "Submit property information" })
      .count(),
    0,
  );
  const repeated = await submit("seller", input);
  assert.equal(repeated.status, 200);
  assert.equal((await repeated.json()).status, "completed");
  const stale = await submit("seller", {
    ...input,
    details: "stale conflicting disclosure",
  });
  assert.equal(stale.status, 200);
  assert.equal(JSON.parse((await stale.json()).output_json).accepted, 0);
  const db = new DatabaseSync(join(dir, "sellerfirm/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    const rows = db
      .prepare(
        "SELECT revision,alterations,details FROM property_questionnaire",
      )
      .all();
    assert.deepEqual(
      rows.map((r) => ({ ...r })),
      [{ revision: 1, alterations: "yes", details: input.details }],
    );
  } finally {
    db.close();
  }
  mkdirSync(join(dir, "screenshots"), { recursive: true });
  await lawyer.screenshot({
    path: join(dir, "screenshots/property-questionnaire.png"),
  });
  console.log(
    "Seller disclosure submitted and opened by seller conveyancer. Foreign read and conveyancer write denied. Replay and stale write preserved one revision.",
  );
});
