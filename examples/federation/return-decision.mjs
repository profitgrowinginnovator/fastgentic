// Run at the buyer. A peer can transmit the completed decision but cannot supply the human choice.
import { ownedEvidenceReview } from "./owned-evidence-review.mjs";
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { read } from "../travel/runtime.mjs";
import { connectPeer } from "./peer-client.mjs";
import { host } from "../house-buying/deploy.mjs";
const [buyer, id, connection] = process.argv.slice(2);
if (!connection || !/^local-[0-9]+-[0-9]+$/.test(id))
  throw Error(
    "Supply BUYER_WORKSPACE COMPLETED_EVIDENCE_REVIEW PRIVATE_SELLER_DECISION_CONNECTION",
  );
const profile = read(join(buyer, "deployment.json"));
const dir = join(buyer, ".fastgentic/fixture");
const business = new DatabaseSync(join(dir, "sql/business.sqlite"), {
  readOnly: true,
});
const state = new DatabaseSync(join(dir, "state/executions.sqlite"), {
  readOnly: true,
});
let row;
try {
  const record = ownedEvidenceReview(state, profile, id);
  if (record.status !== "completed")
    throw Error("Expected the completed buyer evidence workflow");
  row = business
    .prepare(
      "SELECT case_id,subject,review_task,revision,evidence,response_id,decision,event_revision FROM evidence_review WHERE execution=? AND cancelled=0 AND decision IS NOT NULL",
    )
    .get(id);
  const output = JSON.parse(record.output_json);
  if (
    !row ||
    !["accept", "reopen"].includes(row.decision) ||
    !Number.isSafeInteger(row.event_revision) ||
    ![
      "case_id",
      "subject",
      "review_task",
      "revision",
      "evidence",
      "response_id",
      "decision",
    ].every((k) => output[k] === row[k])
  )
    throw Error("No matching durable decision");
  const events = state
    .prepare(
      "SELECT body FROM events WHERE tenant=? AND json_extract(body,'$.execution')=? AND json_extract(body,'$.expected_revision')=? AND json_extract(body,'$.subscription')='evidence_decision' LIMIT 2",
    )
    .all(record.tenant, id, row.event_revision);
  const e = events.length === 1 && JSON.parse(events[0].body);
  if (
    e.producer !== profile.identities.reviewer.actor ||
    JSON.parse(e.payload_json).choice !== row.decision
  )
    throw Error("Missing assigned reviewer decision");
} finally {
  state.close();
  business.close();
}
const { case_id, event_revision, ...payload } = row;
const send = await connectPeer(connection);
const receipt = await send(
  id,
  "fastgentic.evidence-decision@1",
  case_id,
  payload,
  Date.now() + 300000,
);
if (
  receipt.case_id !== case_id ||
  receipt.decision_id !== id ||
  !Object.entries(payload).every(([k, v]) => receipt[k] === v)
)
  throw Error("Seller receipt does not match the buyer decision");
const ack = await host(
  buyer,
  "run",
  "response_notifier",
  "ack_evidence_decision",
  "buyerlegal.ack_evidence_decision@1",
  {
    case_id,
    subject: row.subject,
    review_task: row.review_task,
    revision: row.revision,
    execution: id,
    response_id: row.response_id,
    decision: row.decision,
  },
);
if (ack.status !== "completed")
  throw Error(
    "Seller applied the decision. Reconcile by resending the identical completed buyer execution.",
  );
console.log(
  JSON.stringify({
    execution: id,
    response_id: row.response_id,
    decision: row.decision,
    seller_revision: row.revision + 1,
  }),
);
