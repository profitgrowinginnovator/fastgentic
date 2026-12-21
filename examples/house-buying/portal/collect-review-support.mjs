import { createHash } from "node:crypto";
import { existsSync, realpathSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { legalEvidence } from "./firm-dossier.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";

export async function collectReviewSupport(path, rev, execution) {
const revision = Number(rev);
if (
  !path ||
  !Number.isSafeInteger(revision) ||
  revision < 1 ||
  !/^(?:local|resident)-[0-9]+-[0-9]+$/.test(execution ?? "")
)
  throw Error(
    "Supply PRIVATE_VISITOR OFFER_REVISION COMPLETED_FIRM_AML_EXECUTION",
  );
const root = resolve(path),
  funding = join(root, "funding/buyerfunding"),
  advice = join(root, "advice/buyer-firm"),
  case_id = "FG-CONV-001";
const json = (file) => JSON.parse(readFileSync(file, "utf8"));
function query(path, sql, ...args) {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    return db.prepare(sql).get(...args);
  } finally {
    db.close();
  }
}
const legal = legalEvidence(root),
  profile = json(join(advice, "durable.json"));
const aml = JSON.parse(
  query(
    join(advice, "state/executions.sqlite"),
    "SELECT record FROM executions WHERE id=?",
    execution,
  )?.record ?? "null",
);
if (
  aml?.status !== "completed" ||
  aml.route !== "aml" ||
  aml.contract !== "buyerfirmadvice.aml@1" ||
  aml.actor !== profile.identities.buyer_firm.actor ||
  aml.tenant !== profile.identities.buyer_firm.tenant ||
  aml.application_digest !==
    JSON.parse(json(resolve(advice, profile.routes.aml.release)).manifest)
      .sha256 ||
  JSON.parse(aml.input_json).case_id !== case_id
)
  throw Error("Expected authenticated AML advice for this case");
const draft = JSON.parse(aml.output_json);
if (
  draft.status !== "draft" ||
  !(draft.tokens?.output > 0) ||
  typeof draft.text !== "string" ||
  !draft.text.trim() ||
  !draft.citations?.some((c) => c.id === "gift" && c.version === 1)
)
  throw Error("AML draft must cite the gift declaration");
const gift = query(
  join(funding, "sql/business.sqlite"),
  "SELECT g.task,g.digest FROM gift_submission g JOIN gift_fixture f USING(digest,data_hex) WHERE case_id=? AND revision<=? ORDER BY revision DESC LIMIT 1",
  case_id,
  revision,
);
const reviewer = json(join(funding, "deployment.json")).identities.buyer_firm;
const claim =
  gift &&
  query(
    join(funding, "workforce/workforce.db"),
    `SELECT h.actor,h.revision FROM review r JOIN offer o USING(tenant,task)
     JOIN review_history h USING(tenant,task) WHERE r.tenant=? AND r.task=? AND r.original=?
     AND o.case_id=? AND o.skill='gift-review' AND o.assignee=? AND h.actor=o.assignee AND h.action='claim'
     ORDER BY h.revision DESC LIMIT 1`,
    reviewer.tenant,
    gift.task,
    gift.digest,
    case_id,
    reviewer.actor,
  );
if (!claim)
  throw Error("A buyer-firm reviewer must claim the submitted gift document");
const materials = legal.questions.map((q) => [
  q.subject === "extension-certificate"
    ? "missing_certificate"
    : "covenant_consent",
  "Accepted " + q.subject + " revision " + q.revision + " · " + q.evidence,
  q,
]);
materials.push([
  "gifted_deposit",
  "Claimed gift " + gift.task + ". AML draft: " + draft.text,
  [execution, gift, claim, draft],
]);
for (const [finding, summary, support] of materials) {
  const attestation = createHash("sha256")
    .update(JSON.stringify([case_id, revision, legal, finding, support]))
    .digest("hex");
  const receipt = await invokeDelivery(
    funding,
    "buyerfunding",
    "support_delivery",
    "receive_support",
    { case_id, revision, finding, summary, attestation },
  );
  if (receipt.attestation !== attestation || receipt.finding !== finding)
    throw Error("Support receipt mismatch");
  console.log("Evidence ready for human review", finding, attestation);
}

}
if (process.argv[1] && existsSync(process.argv[1]) && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) await collectReviewSupport(...process.argv.slice(2));
