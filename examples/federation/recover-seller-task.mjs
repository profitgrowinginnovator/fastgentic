// The seller's notifier reconciles a waiting peer task after a delivery or restart.
import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { host } from "../house-buying/deploy.mjs";
import { read } from "../travel/runtime.mjs";
import { authorisedTaskResponse } from "./seller-task.mjs";

function row(file, sql, ...params) {
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    return db.prepare(sql).get(...params);
  } finally {
    db.close();
  }
}

export async function recoverSellerTask(firm, id) {
  const deployment = read(join(firm, "deployment.json"));
  const peer = deployment.identities.enquiry_task;
  const entry = row(
    join(firm, "state/executions.sqlite"),
    "SELECT record FROM executions WHERE id=?",
    id,
  );
  const record = entry && JSON.parse(entry.record);
  if (
    record?.route !== "track_enquiry" ||
    record.contract !== "sellerfirm.track_enquiry@1" ||
    record.tenant !== peer.tenant ||
    record.actor !== peer.actor ||
    record.application_digest !==
      JSON.parse(read(deployment.routes.track_enquiry.release).manifest).sha256
  )
    throw Error("Expected a delegated task for the assigned buyer firm");
  const current = {
    execution: id,
    status: record.status,
    revision: record.revision,
    subscription: record.subscription,
  };
  if (
    record.status !== "waiting" ||
    record.subscription !== "authorised_response"
  )
    return current;
  const input = JSON.parse(record.input_json);
  if (input.deadline <= Date.now()) return current;
  const response = row(
    join(firm, "sql/business.sqlite"),
    authorisedTaskResponse,
    { 1: input.case_id, 2: input.subject, 3: input.review_task },
  );
  if (!response) return current;
  return host(
    firm,
    "deliver",
    "seller_notifier",
    id,
    String(record.revision),
    record.subscription,
    "response-" + response.response_id,
    { choice: "ready" },
  );
}

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [firm, execution] = process.argv.slice(2);
  if (!execution) throw Error("Supply SELLER_WORKSPACE DELEGATED_TASK_ID");
  console.log(JSON.stringify(await recoverSellerTask(firm, execution)));
}
