import assert from "node:assert/strict";
import { createPrivateKey } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { withGateway } from "./browser-session.mjs";
import { host } from "../deploy.mjs";
import { instruct, onboard } from "../coordinator/instruction.mjs";
const work = process.argv[2] && resolve(process.argv[2]);
if (!work)
  throw Error("Supply a freshly prepared private coordinator workspace");
const dir = join(work, "coordinator"),
  case_id = "FG-CONV-001";
const intake = {
  case_id,
  title: "DEMO-0001",
  address: "18 Willow Avenue, fictional Surrey",
  price_pence: 62500000,
};
assert.equal(
  (
    await host(
      dir,
      "run",
      "estate_agent",
      "create_case",
      "coordinator.create_case@1",
      intake,
    )
  ).status,
  "completed",
);
async function open(url, browser) {
  const ctx = await browser.newContext(),
    page = await ctx.newPage();
  page.setDefaultTimeout(45000);
  await page.goto(url);
  await page
    .getByLabel("Role credential")
    .fill(readFileSync(join(work, "credentials", "buyer_firm"), "utf8"));
  await page.getByRole("button", { name: "Open workspace" }).click();
  await page.getByRole("button", { name: "Refresh case" }).click();
  await page.getByRole("heading", { name: "Sale progress" }).waitFor();
  return { ctx, page };
}
const instructions = (page) =>
  page
    .getByText("Party instructions received", { exact: true })
    .locator("..")
    .locator("dd");
await withGateway(work, "coordinator", async (url, browser) => {
  const { ctx, page } = await open(url, browser);
  assert.equal(await instructions(page).innerText(), "0");
  await page.getByRole("button", { name: "Watch shared progress" }).click();
  await page.getByText("Watching shared progress.").waitFor();
  await ctx.setOffline(true);
  await page.getByText("Updates paused until this tab reconnects.").waitFor();
  for (const role of ["buyer", "seller"]) {
    const key = createPrivateKey({
      key: readFileSync(join(work, "credentials", role + ".pk8")),
      format: "der",
      type: "pkcs8",
    });
    const instruction = instruct(role, case_id, key, 30, 35);
    assert.deepEqual(
      await onboard(dir, instruction),
      await onboard(dir, instruction),
    );
  }
  await ctx.setOffline(false);
  await page
    .getByText("Shared progress updated · change 3", { exact: true })
    .waitFor();
  assert.deepEqual(
    await page
      .getByRole("region", { name: "Updates seen in this session" })
      .locator("li")
      .allTextContents(),
    ["Change 3 · offer revision 1"],
  );
  assert.equal(await instructions(page).innerText(), "2");
  await page.getByRole("button", { name: "Stop watching" }).click();
  await page.getByRole("button", { name: "Sign out" }).click();
  await page.getByLabel("Role credential").waitFor();
});
await withGateway(work, "coordinator", async (url, browser) => {
  const { page } = await open(url, browser);
  assert.equal(await instructions(page).innerText(), "2");
});
const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(
    db
      .prepare("SELECT sequence FROM public_case_revision WHERE case_id=?")
      .get(case_id).sequence,
    3,
  );
  assert.equal(
    db
      .prepare("SELECT count(*) n FROM participant WHERE case_id=?")
      .get(case_id).n,
    2,
  );
} finally {
  db.close();
}
console.log(
  "Authenticated observer caught up from cursor 1 to 3 after an offline interval; two replayed instructions added zero events. A new gateway recovered the same projection.",
);
