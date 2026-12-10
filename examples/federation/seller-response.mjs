import { host } from "../conveyancing/deploy.mjs";
// Run at the seller firm. Only the countersigned case reference and authorised response leave its store.
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { read } from "../travel/runtime.mjs";
import { connectPeer } from "./peer-client.mjs";

const [seller, approval, connection] = process.argv.slice(2);
if (!connection || !/^local-[0-9]+-[0-9]+$/.test(approval))
  throw Error(
    "Supply SELLER_FIRM_WORKSPACE AUTHORISATION_EXECUTION PRIVATE_BUYER_CONNECTION",
  );
const profile = read(join(seller, "deployment.json"));
const state = new DatabaseSync(join(seller, "state/executions.sqlite"), {
  readOnly: true,
});
const records = new DatabaseSync(join(seller, "sql/business.sqlite"), {
  readOnly: true,
});
let payload, resource, expires;
try {
  const raw = state
    .prepare("SELECT record FROM executions WHERE id=?")
    .get(approval);
  const record = raw && JSON.parse(raw.record);
  const identity = profile.identities.seller_firm;
  if (
    record?.status !== "completed" ||
    record.route !== "authorise" ||
    record.actor !== identity.actor ||
    record.tenant !== identity.tenant ||
    record.contract !== "sellerfirm.authorise@1" ||
    record.application_digest !==
      JSON.parse(read(profile.routes.authorise.release).manifest).sha256
  )
    throw Error(
      "Expected a completed authorisation from the assigned seller conveyancer",
    );
  const output = JSON.parse(record.output_json);
  const row = records
    .prepare(
      "SELECT * FROM question WHERE case_id=? AND subject=? AND status='authorised' AND revision=? AND evidence=? AND reason=?",
    )
    .get(
      output.case_id,
      output.subject,
      output.revision,
      output.evidence,
      output.reason,
    );
  if (
    !row ||
    output.status !== "authorised" ||
    !/^[a-f0-9]{64}$/.test(row.evidence) ||
    row.deadline <= Date.now()
  )
    throw Error("Seller authorisation expired or superseded");
  resource = row.case_id;
  payload = {
    subject: row.subject,
    review_task: row.review_task,
    revision: row.revision,
    evidence: row.evidence,
    reason: row.reason,
  };
  expires = Math.min(row.deadline, Date.now() + 300000);
} finally {
  records.close();
  state.close();
}
async function recordDelivery(route) {
  if (!profile.routes.queue_response) return; // Original seller profiles can send a response but cannot receive a decision.
  const r = await host(
    seller,
    "run",
    "response_sender",
    route,
    "sellerfirm." + route + "@1",
    { case_id: resource, ...payload, response_id: approval },
  );
  if (r.status !== "completed")
    throw Error("Could not record the seller response delivery");
}
await recordDelivery("queue_response");
const send = await connectPeer(connection);
const receipt = await send(
  approval,
  "fastgentic.authorised-evidence@1",
  resource,
  payload,
  expires,
);
if (
  receipt.case_id !== resource ||
  receipt.response_id !== approval ||
  !Object.entries(payload).every(([key, v]) => receipt[key] === v)
)
  throw Error("Buyer receipt does not match the authorised seller response");
await recordDelivery("ack_response");
console.log(
  JSON.stringify({
    case_id: resource,
    subject: payload.subject,
    revision: receipt.revision,
    response_id: approval,
    evidence: receipt.evidence,
  }),
);
