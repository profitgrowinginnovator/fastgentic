// Run at the buyer after delivery or restart. Wake only a matching, currently waiting execution.
import { ownedEvidenceReview } from "./owned-evidence-review.mjs";
import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { host } from "../house-buying/deploy.mjs";
import { read } from "../travel/runtime.mjs";
export async function recoverResponse(buyer, execution) {
  const workspace = join(buyer, ".fastgentic/fixture");
  const state = new DatabaseSync(join(workspace, "state/executions.sqlite"), {
    readOnly: true,
  });
  const business = new DatabaseSync(join(workspace, "sql/business.sqlite"), {
    readOnly: true,
  });
  let record, row, key;
  try {
    record = ownedEvidenceReview(
      state,
      read(join(buyer, "deployment.json")),
      execution,
    );
    key = JSON.parse(record.input_json);
    row = business
      .prepare(
        "SELECT response_id,execution FROM evidence_review WHERE case_id=? AND subject=? AND review_task=? AND revision=?",
      )
      .get(key.case_id, key.subject, key.review_task, key.revision);
  } finally {
    business.close();
    state.close();
  }
  const summary = {
    execution,
    status: record.status,
    revision: record.revision,
    subscription: record.subscription,
  };
  if (record.status === "cancelled" && (!row || row.execution !== execution))
    return summary;
  const waiting =
    record.status === "waiting" && record.subscription === "evidence_arrived";
  if (!waiting && record.status !== "cancelled") return summary;
  const action = waiting ? "bind_evidence_review" : "cancel_evidence_review";
  if (!waiting || row?.execution !== execution) {
    const bound = await host(
      buyer,
      "run",
      "response_notifier",
      action,
      "buyerlegal." + action + "@1",
      { ...key, execution },
    );
    if (bound.status !== "completed")
      throw Error("Could not reconcile the buyer's execution ownership");
  }
  if (!waiting || !row?.response_id) return summary;
  return host(
    buyer,
    "deliver",
    "response_notifier",
    execution,
    String(record.revision),
    "evidence_arrived",
    "arrived-" + row.response_id,
    { choice: "received" },
  );
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [buyer, execution] = process.argv.slice(2);
  if (!execution)
    throw Error("Supply BUYER_WORKSPACE EVIDENCE_REVIEW_EXECUTION");
  console.log(JSON.stringify(await recoverResponse(buyer, execution)));
}
