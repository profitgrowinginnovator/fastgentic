// Publish the exact checkpoint for the buyer UI after a seller response is durably received.
import { ownedEvidenceReview } from "./owned-evidence-review.mjs";
import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { read } from "../travel/runtime.mjs";
import { host } from "../conveyancing/deploy.mjs";
export async function publishResponseTask(buyer, execution) {
  const deployment = read(join(buyer, "deployment.json"));
  const directory = join(buyer, ".fastgentic/fixture");
  const state = new DatabaseSync(join(directory, "state/executions.sqlite"), {
    readOnly: true,
  });
  const business = new DatabaseSync(join(directory, "sql/business.sqlite"), {
    readOnly: true,
  });
  let prompt;
  try {
    const record = ownedEvidenceReview(state, deployment, execution);
    if (
      record.status !== "waiting" ||
      record.subscription !== "evidence_decision"
    )
      throw Error("Expected the buyer's waiting evidence decision");
    const key = JSON.parse(record.input_json);
    const response = business
      .prepare(
        "SELECT response_id,evidence,reason FROM evidence_review WHERE case_id=? AND subject=? AND review_task=? AND revision=? AND response_id IS NOT NULL AND decision IS NULL",
      )
      .get(key.case_id, key.subject, key.review_task, key.revision);
    if (!response) throw Error("Missing current authorised response");
    prompt = {
      ...key,
      ...response,
      execution,
      event_revision: record.revision,
    };
  } finally {
    business.close();
    state.close();
  }
  const result = await host(
    buyer,
    "run",
    "response_notifier",
    "publish_evidence_review",
    "buyerlegal.publish_evidence_review@1",
    prompt,
  );
  if (result.status !== "completed")
    throw Error("Evidence decision could not be published");
  return JSON.parse(result.output_json);
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [buyer, execution] = process.argv.slice(2);
  if (!execution)
    throw Error("Supply BUYER_WORKSPACE EVIDENCE_REVIEW_EXECUTION");
  console.log(JSON.stringify(await publishResponseTask(buyer, execution)));
}
