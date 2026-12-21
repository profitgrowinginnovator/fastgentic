import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
if (!process.argv[2])
  throw Error("Supply a private coordinator with a new original offer");
const dir = resolve(process.argv[2]);
const revised = process.argv[3] === "--revised";
if (process.argv[3] && !revised)
  throw Error("Choose --revised for an existing revised visitor case");
async function checkSettlement(url, browser) {
  async function login(role) {
    const page = await (await browser.newContext()).newPage();
    page.setDefaultTimeout(90000);
    await page.goto(url);
    await page
      .getByLabel("Role credential")
      .fill(readFileSync(join(dir, "credentials", role), "utf8"));
    await page.getByRole("button", { name: "Open workspace" }).click();
    return page;
  }
  const agent = await login("estate_agent");
  await agent
    .getByRole("button", {
      name: revised ? "Refresh case" : "Record accepted offer",
    })
    .click();
  await agent.getByRole("heading", { name: "Sale progress" }).waitFor();
  assert.equal(
    await agent.getByRole("form", { name: "Reconcile settlement" }).count(),
    0,
  );
  const page = await login("settlement_clerk");
  await page.getByRole("button", { name: "Refresh case" }).click();
  const confirm = page.getByRole("button", {
    name: "Confirm settlement figures",
  });
  await confirm.waitFor();
  assert.equal(await confirm.isDisabled(), true);
  for (const [label, amount] of [
    ["Mortgage advance", "500000"],
    ["Buyer fees", "2000"],
    ["Deposit already paid", "62500"],
    ["Seller mortgage redemption", "700000"],
  ])
    await page.getByLabel(label + " in pounds").fill(amount);
  await confirm.click();
  await page.getByRole("alert").waitFor();
  const redemption = page.getByLabel("Seller mortgage redemption in pounds");
  await redemption.fill("400000");
  await confirm.click();
  await page.getByRole("heading", { name: "Reconciled settlement" }).waitFor();
  const region = page.getByRole("region", { name: "Reconciled settlement" });
  assert.deepEqual(await region.locator("dd").allTextContents(), [
    revised ? "£117,000.00" : "£127,000.00",
    revised ? "£215,000.00" : "£225,000.00",
  ]);
  mkdirSync(join(dir, "screenshots"), { recursive: true });
  await page.screenshot({
    path: join(dir, "screenshots/settlement-clerk.png"),
  });
  const receipt = page.getByText(/Settlement receipt/).locator("samp");
  const first = await receipt.textContent();
  await confirm.click();
  await page.waitForFunction(
    (old) =>
      Array.from(document.querySelectorAll("samp")).some(
        (x) => /^(?:local|resident)-[0-9]+-[0-9]+$/.test(x.textContent) && x.textContent !== old,
      ),
    first,
  );
  await redemption.fill("399999");
  await confirm.click();
  await page.getByRole("alert").waitFor();
  const post = (path, key, body) =>
    fetch(url + path, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + key,
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(30000),
    });
  const session = await post(
    "/local-access-token",
    readFileSync(join(dir, "credentials/buyer"), "utf8"),
    {},
  );
  assert.equal(
    (
      await post(
        "/invoke/coordinator.reconcile",
        (await session.json()).access_token,
        { case_id: "FG-CONV-001" },
      )
    ).status,
    403,
  );
  const db = new DatabaseSync(join(dir, "coordinator/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.deepEqual(
      db
        .prepare("SELECT revision,redemption,proceeds FROM settlement")
        .all()
        .map((r) => ({ ...r })),
      [
        {
          revision: revised ? 2 : 1,
          redemption: 40000000,
          proceeds: revised ? 21500000 : 22500000,
        },
      ],
    );
  } finally {
    db.close();
  }
  console.log(
    "Clerk reconciled revision",
    revised ? 2 : 1,
    "in the browser",
    first,
    "; duplicate and conflicting requests left one statement; buyer request denied.",
  );
}
await withGateway(
  dir,
  "coordinator",
  checkSettlement,
  revised ? join(dir, "../web") : undefined,
);
