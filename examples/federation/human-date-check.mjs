// Requires the three signed workspaces after the human price acceptance journey.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync, mkdirSync } from "node:fs";
import { withGateway } from "../house-buying/portal/browser-session.mjs";
import { host } from "../house-buying/deploy.mjs";
import { clientRoles } from "./client-terms.mjs";
import { datePeers } from "./date-consent.mjs";
import { query } from "./price-delivery.mjs";
import { sendDay } from "./send-day.mjs";

const [estate, buyer, seller] = process.argv.slice(2);
if (!seller)
  throw Error("Supply ESTATE_PORTAL BUYER_FUNDING_PORTAL SELLER_PORTAL");
const office = { buyer: resolve(buyer), seller: resolve(seller) },
  receiver = join(resolve(estate), "estatefirm");
const receiptDB = join(receiver, "sql/business.sqlite");
const match = () =>
  query(
    receiptDB,
    "SELECT * FROM peer_agreed_day WHERE case_id=?",
    "FG-CONV-001",
  );
const instructions = {};
for (const [role, day, expected] of [
  ["buyer", 30, null],
  ["seller", 32, null],
  ["buyer", 32, 32],
]) {
  const { application } = clientRoles[role],
    firm = join(office[role], application);
  const { address } = datePeers.find((p) => p.role === role),
    route = role + "_calendar",
    connection = join(estate, route + ".json");
  const prior = instructions[role];
  await withGateway(office[role], application, async (url, browser) => {
    const ctx = await browser.newContext(),
      page = await ctx.newPage();
    page.setDefaultTimeout(90000);
    try {
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(office[role], "credentials", role), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      const pane = page.getByRole("region", {
        name: "Completion day instruction",
      });
      await pane
        .getByRole("button", { name: "Check my date proposal" })
        .click();
      await pane.getByLabel("Proposed case day").fill(String(day));
      await pane
        .getByRole("button", { name: "Share day with estate firm" })
        .click();
      const status = pane.getByRole("status");
      await status.waitFor();
      const id = /^Date instruction recorded · ((?:local|resident)-[0-9]+-[0-9]+)$/.exec(
        await status.innerText(),
      );
      assert.ok(id);
      instructions[role] = id[1];
      mkdirSync(join(office[role], "screenshots"), { recursive: true });
      await pane.screenshot({
        path: join(office[role], "screenshots", role + "-day-" + day + ".png"),
      });
    } finally {
      await ctx.close();
    }
  });
  if (prior)
    await assert.rejects(
      sendDay(firm, role, prior, connection),
      /No matching date instruction/,
    );
  for (let i = 0; i < 2; i++) {
    const listen = async () => {
      for (let j = 0; j < 2; j++)
        assert.equal(
          (
            await host(receiver, "run", route, route, "adapter.a2a@1", {
              listen: address,
            })
          ).status,
          "completed",
        );
    };
    const [receipt] = await Promise.all([
      sendDay(firm, role, instructions[role], connection),
      listen(),
    ]);
    assert.equal(receipt.day, day);
    assert.equal(match()?.day ?? null, expected);
    if (!i)
      console.log(
        role,
        "day",
        day,
        "source",
        instructions[role],
        "estate receipt",
        receipt.date_id,
        "matched day",
        expected,
      );
  }
}
assert.equal(query(receiptDB, "SELECT count(*) n FROM peer_date").n, 3);
console.log(
  "Three authenticated client instructions, three estate receipts after duplicate delivery. Conflicting days remained pending; the buyer's amendment matched day 32.",
);
