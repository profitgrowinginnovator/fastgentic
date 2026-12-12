// Independent real-WASM qualification: synthetic people decide; the carrier only delivers.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { host } from "../house-buying/deploy.mjs";
import { query } from "../federation/price-delivery.mjs";
import { watchTransport, pendingDeliveries } from "./transport.mjs";
const root = resolve(process.argv[2] ?? "");
if (!process.argv[2])
  throw Error("Supply an unused introduced showcase session");
const estate = join(root, "portfolio/estatefirm"),
  buyer = join(root, "funding/buyerfunding"),
  seller = join(root, "seller/sellerfirm");
const sql = (firm, text, ...args) =>
  query(join(firm, "sql/business.sqlite"), text, ...args);
assert.equal(sql(estate, "SELECT count(*) n FROM proposal_receipt").n, 0);
const controller = new AbortController();
const carrier = watchTransport(root, controller.signal, { budgetMs: 900000 });
let carrierError;
carrier.catch((error) => {
  carrierError = error;
});
async function wait(test) {
  const deadline = Date.now() + 180000;
  while (Date.now() < deadline) {
    if (carrierError) throw carrierError;
    const result = test();
    if (result) return result;
    await delay(500);
  }
  throw Error("Timed out waiting for actual carrier receipt");
}
async function act(firm, actor, route, name, input) {
  const result = await host(
    firm,
    "run",
    actor,
    route,
    name + "." + route + "@1",
    input,
  );
  assert.equal(result.status, "completed");
  console.log("Synthetic participant", actor, route, result.execution);
  return result;
}
try {
  const input = { case_id: "FG-CONV-001", revision: 2, price_pence: 61500000 };
  await act(buyer, "buyer_firm", "offer_propose_revision", "buyerfunding", {
    ...input,
    revision: 1,
  });
  const proposal = await wait(() =>
    sql(estate, "SELECT * FROM proposal_receipt WHERE revision=2"),
  );
  assert.equal(proposal.price_pence, 61500000);
  assert.equal(
    sql(estate, "SELECT count(*) n FROM offer_circulation").n,
    0,
    "Carrier cannot circulate on behalf of the agent",
  );
  await act(
    estate,
    "estate_agent",
    "circulate_survey_offer",
    "estatefirm",
    input,
  );
  for (const [role, firm, name] of [
    ["buyer", buyer, "buyerfunding"],
    ["seller", seller, "sellerfirm"],
  ]) {
    const terms = await wait(() =>
      sql(firm, "SELECT * FROM client_terms WHERE revision=2"),
    );
    assert.equal(
      sql(firm, "SELECT count(*) n FROM client_instruction").n,
      0,
      "Carrier cannot approve a price",
    );
    await act(firm, role, "instruct_estate", name, {
      ...terms,
      decision: "accept",
    });
    await wait(() =>
      sql(
        estate,
        "SELECT 1 FROM peer_price_decision WHERE role=? AND revision=2",
        role,
      ),
    );
  }
  assert.equal(
    sql(estate, "SELECT status FROM offer WHERE revision=2").status,
    "accepted",
  );
  for (const [role, firm, name, sequence, day] of [
    ["buyer", buyer, "buyerfunding", 1, 30],
    ["seller", seller, "sellerfirm", 1, 32],
    ["buyer", buyer, "buyerfunding", 2, 32],
  ]) {
    await act(firm, role, "share_completion_day", name, {
      case_id: input.case_id,
      revision: 2,
      proposal_id: proposal.proposal_id,
      sequence,
      day,
    });
    await wait(() =>
      sql(
        estate,
        "SELECT 1 FROM peer_date WHERE role=? AND sequence=? AND day=?",
        role,
        sequence,
        day,
      ),
    );
    if (role === "seller")
      assert.equal(
        sql(estate, "SELECT count(*) n FROM peer_agreed_day").n,
        0,
        "Conflicting dates stay unagreed",
      );
  }
  assert.equal(sql(estate, "SELECT day FROM peer_agreed_day").day, 32);
  await wait(() => pendingDeliveries(root).length === 0);
  const events = readFileSync(join(root, "transport-audit.jsonl"), "utf8")
    .trim()
    .split("\n")
    .map(JSON.parse);
  assert.equal(events.filter((e) => e.phase === "unconfirmed").length, 0);
  assert.equal(events.filter((e) => e.phase === "receipt").length, 8);
  console.log(
    "Eight verified A2A deliveries; no invented circulation, client decisions or agreed date.",
  );
} finally {
  controller.abort();
  await carrier;
}
console.log(
  "Manual carrier stopped and retained the original isolated stores.",
);
