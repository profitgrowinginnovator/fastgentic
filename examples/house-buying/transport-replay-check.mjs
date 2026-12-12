// Reuse retained signed approvals; real receivers must acknowledge without duplicating business rows.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { carry } from "./transport-worker.mjs";
import { query } from "../federation/price-delivery.mjs";
const root = resolve(process.argv[2] ?? "");
if (!process.argv[2]) throw Error("Supply the completed flagship session");
const latest = (route) =>
  query(
    join(root, "sale/coordinator/state/executions.sqlite"),
    "SELECT id FROM executions WHERE json_extract(record,'$.route')=? AND json_extract(record,'$.status')='completed' ORDER BY rowid DESC LIMIT 1",
    route,
  ).id;
const sellerDB = join(root, "seller/sellerfirm/sql/business.sqlite");
const estateDB = join(root, "portfolio/estatefirm/sql/business.sqlite");
const review = query(
  sellerDB,
  "SELECT review_task FROM question LIMIT 1",
).review_task;
const before = [
  query(sellerDB, "SELECT count(*) n FROM question").n,
  query(estateDB, "SELECT count(*) n FROM peer_milestone").n,
];
await carry(root, "enquiry", "seller", review);
console.log(
  "Actual countersigned enquiry replay acknowledged with original task and payload.",
);
for (const [phase, route] of [
  ["exchanged", "exchange"],
  ["completed", "complete"],
]) {
  await carry(
    root,
    "milestone",
    phase,
    latest(route),
    latest("record_buyer_offer"),
  );
  console.log("Actual authorised", phase, "milestone replay acknowledged.");
}
assert.deepEqual(
  [
    query(sellerDB, "SELECT count(*) n FROM question").n,
    query(estateDB, "SELECT count(*) n FROM peer_milestone").n,
  ],
  before,
);
await assert.rejects(
  carry(root, "arbitrary-command", "seller", "invalid"),
  /Unknown fixed transport operation/,
);
console.log(
  "Two original enquiries and two lifecycle milestones retained; zero duplicate business effects; arbitrary operation denied.",
);
