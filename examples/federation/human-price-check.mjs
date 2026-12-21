// End-to-end qualification on three separate workspaces. Each sender opens only its own firm.
import assert from "node:assert/strict";
import { readFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { host } from "../house-buying/deploy.mjs";
import { withGateway } from "../house-buying/portal/browser-session.mjs";
import { clientRoles } from "./client-terms.mjs";
import { decisionPeers } from "./estate-consent.mjs";
import { sendPrice } from "./price-delivery.mjs";
const [e, b, s] = process.argv.slice(2);
if (!s) throw Error("Supply ESTATE_PORTAL BUYER_FUNDING_PORTAL SELLER_PORTAL");
const estate = resolve(e),
  origin = join(estate, "estatefirm");
const offices = { buyer: resolve(b), seller: resolve(s) };
function query(firm, file, sql, ...params) {
  const db = new DatabaseSync(join(firm, file), { readOnly: true });
  try {
    return db.prepare(sql).get(...params);
  } finally {
    db.close();
  }
}
const current = () =>
  query(
    origin,
    "sql/business.sqlite",
    "SELECT * FROM offer WHERE case_id='FG-CONV-001' ORDER BY revision DESC LIMIT 1",
  );
const circulation = query(
  origin,
  "state/executions.sqlite",
  "SELECT id FROM executions WHERE json_extract(record,'$.route')='circulate_survey_offer' AND json_extract(record,'$.status')='completed' ORDER BY rowid DESC LIMIT 1",
);
assert.ok(circulation);
async function receive(firm, route, address) {
  for (let i = 0; i < 2; i++) {
    const response = await host(firm, "run", route, route, "adapter.a2a@1", {
      listen: address,
    });
    assert.equal(response.status, "completed", JSON.stringify(response));
  }
}
const votes = {};
for (const role of ["buyer", "seller"]) {
  const { application, address } = clientRoles[role],
    office = offices[role],
    firm = join(office, application);
  const [terms] = await Promise.all([
    sendPrice(
      origin,
      role,
      "circulate",
      circulation.id,
      join(office, "estate-circulation.json"),
    ),
    receive(firm, "estate_circulation", address),
  ]);
  const input = { ...terms, decision: "accept" };
  const unauthorised = role === "buyer" ? "buyer_firm" : "seller_firm";
  await assert.rejects(
    host(
      firm,
      "run",
      unauthorised,
      "instruct_estate",
      application + ".instruct_estate@1",
      input,
    ),
    /denied/i,
  );
  await withGateway(office, application, async (url, browser) => {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    page.setDefaultTimeout(90000);
    try {
      await page.goto(url);
      await page
        .getByLabel("Role credential")
        .fill(readFileSync(join(office, "credentials", role), "utf8"));
      await page.getByRole("button", { name: "Open workspace" }).click();
      const pane = page.getByRole("region", {
        name: "Estate price instruction",
      });
      await pane
        .getByRole("button", { name: "Check circulated terms" })
        .click();
      await pane
        .getByText("Revision 2 · £615,000.00", { exact: true })
        .waitFor();
      await pane.getByRole("button", { name: "Accept and share" }).click();
      const receipt = pane.getByRole("status");
      await receipt.waitFor();
      const match = (await receipt.innerText()).match(
        /^Instruction recorded · ((?:local|resident)-[0-9]+-[0-9]+)$/,
      );
      assert.ok(match);
      votes[role] = match[1];
      mkdirSync(join(office, "screenshots"), { recursive: true });
      await pane.screenshot({
        path: join(office, "screenshots", role + "-estate-instruction.png"),
      });
    } finally {
      await ctx.close();
    }
  });
  const channel = role + "_consent",
    destination = decisionPeers.find((v) => v.role === role);
  const wrongConnection = join(
    estate,
    (role === "buyer" ? "seller" : "buyer") + "_consent.json",
  );
  await assert.rejects(
    sendPrice(
      firm,
      role,
      "decide",
      "missing-origin-execution",
      wrongConnection,
    ),
    /No matching authorised execution/,
  );
  await assert.rejects(
    sendPrice(firm, role, "decide", votes[role], wrongConnection),
    /Wrong price disclosure recipient/,
  );
  for (let n = 0; n < 2; n++) {
    await Promise.all([
      sendPrice(
        firm,
        role,
        "decide",
        votes[role],
        join(estate, channel + ".json"),
      ),
      receive(origin, channel, destination.address),
    ]);
    assert.equal(current().status, role === "buyer" ? "proposed" : "accepted");
  }
  console.log(
    role,
    "shared price instruction from signed execution",
    votes[role],
    "; estate status",
    current().status,
  );
}
assert.equal(
  query(
    origin,
    "sql/business.sqlite",
    "SELECT count(*) n FROM peer_price_decision",
  ).n,
  2,
);
console.log(
  "Two human browser instructions. Three private deployments. One accepted revision and two distinct estate receipts after replay.",
);
