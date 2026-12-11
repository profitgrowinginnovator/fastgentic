// Operator qualification harness; each named sender runs as a separate process with its own firm's paths.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { host } from "../conveyancing/deploy.mjs";
const [source, task, buyerRoot, sellerRoot, choice = "reopen"] =
  process.argv.slice(2);
if (!sellerRoot || !["accept", "reopen"].includes(choice))
  throw Error(
    "Supply BUYER_SOURCE_REVIEW_WORKSPACE ORIGINAL_REVIEW EMPTY_BUYER_PORTAL EMPTY_SELLER_PORTAL accept|reopen",
  );
const buyer = join(resolve(buyerRoot), "buyerlegal"),
  seller = join(resolve(sellerRoot), "sellerfirm");
const run = (script, ...args) =>
  promisify(execFile)(
    process.execPath,
    [fileURLToPath(new URL(script, import.meta.url)), ...args],
    { timeout: 420000 },
  );
async function listen(identity, route, address, count) {
  for (let i = 0; i < count; i++) {
    const r = await host(seller, "run", identity, route, "adapter.a2a@1", {
      listen: address,
    });
    assert.equal(r.status, "completed");
  }
}
function inspect(path, query, ...args) {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    return db.prepare(query).all(...args);
  } finally {
    db.close();
  }
}
const sellerState = join(seller, "state/executions.sqlite"),
  sellerBusiness = join(seller, "sql/business.sqlite");
const buyerState = join(buyer, ".fastgentic/fixture/state/executions.sqlite"),
  buyerBusiness = join(buyer, ".fastgentic/fixture/sql/business.sqlite");
const { approvedReviewEnquiries } =
  await import("../conveyancing/portal/enquiry-delivery.mjs");
const request = approvedReviewEnquiries(source, task);
await Promise.all([
  listen("a2a_peer", "a2a", "127.0.0.1:49539", 1 + request.enquiries.length),
  run("buyer-enquiry.mjs", source, task, join(sellerRoot, "buyer-peer.json")),
]);
console.log(
  (
    await run(
      "../conveyancing/portal/seller-browser-check.mjs",
      sellerRoot,
      "--authorise-only",
    )
  ).stdout.trim(),
);
const [approval] = inspect(
  sellerState,
  "SELECT id FROM executions WHERE json_extract(record,'$.route')='authorise' AND json_extract(record,'$.status')='completed' AND json_extract(record,'$.actor')='seller-conveyancer'",
);
assert.ok(approval);
console.log(
  (
    await run(
      "buyer-response-check.mjs",
      buyer,
      source,
      task,
      seller,
      approval.id,
      choice,
      "--browser",
    )
  ).stdout.trim(),
);
const [workflow] = inspect(
  buyerState,
  "SELECT id FROM executions WHERE json_extract(record,'$.route')='review_evidence' AND json_extract(record,'$.status')='completed'",
);
assert.ok(workflow);
for (let n = 0; n < 2; n++) {
  const [, response] = await Promise.all([
    listen("decision_peer", "decision_peer", "127.0.0.1:49543", 2),
    run(
      "return-decision.mjs",
      buyer,
      workflow.id,
      join(sellerRoot, "buyer-decision-peer.json"),
    ),
  ]);
  const receipt = JSON.parse(response.stdout);
  assert.equal(receipt.execution, workflow.id);
  assert.equal(receipt.decision, choice);
}
const [local] = inspect(
  sellerBusiness,
  "SELECT status,revision FROM question WHERE review_task=? AND subject='extension-certificate'",
  task,
);
assert.equal(local.status, choice === "reopen" ? "open" : "closed");
assert.equal(local.revision, 4);
assert.equal(
  inspect(
    sellerBusiness,
    "SELECT decision_id FROM buyer_decision_receipt WHERE response_id=?",
    approval.id,
  ).length,
  1,
);
assert.equal(
  inspect(
    sellerBusiness,
    "SELECT delivered FROM seller_response_outbox WHERE response_id=?",
    approval.id,
  )[0].delivered,
  1,
);
assert.equal(
  inspect(
    buyerBusiness,
    "SELECT delivered FROM evidence_review WHERE execution=?",
    workflow.id,
  )[0].delivered,
  1,
);
console.log(
  "Seller",
  local.status,
  "at revision",
  local.revision,
  "after replay; one decision receipt. Both firms independently acknowledged delivery.",
);
