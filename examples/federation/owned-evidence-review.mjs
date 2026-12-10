// Check the durable execution against the buyer's installed, signed application.
import { read } from "../travel/runtime.mjs";

export function ownedEvidenceReview(state, deployment, id) {
  const row = state.prepare("SELECT record FROM executions WHERE id=?").get(id);
  const record = row && JSON.parse(row.record);
  const owner = deployment.identities.evidence_engine;
  if (
    record?.route !== "review_evidence" ||
    record.contract !== "buyerlegal.review_evidence@1" ||
    record.actor !== owner.actor ||
    record.tenant !== owner.tenant ||
    record.application_digest !==
      JSON.parse(read(deployment.routes.review_evidence.release).manifest)
        .sha256
  )
    throw Error("Expected a buyer-owned evidence-review execution");
  return record;
}
