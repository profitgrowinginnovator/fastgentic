// Prepare the private demo operator's request from current firm and coordinator records.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { DatabaseSync } from "node:sqlite";
import manifest from "../knowledge/documents/index.json" with { type: "json" };
import { approvedEnquiries } from "./enquiry-delivery.mjs";
import { pinRequest } from "./authority-relay.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";

const caseId = "FG-CONV-001";
const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

export function legalEvidence(root) {
  const seller = new DatabaseSync(
    join(root, "seller/sellerfirm/sql/business.sqlite"),
    { readOnly: true },
  );
  let questions;
  try {
    questions = seller
      .prepare(
        `SELECT q.subject,q.status,q.revision,q.review_task,q.question_text,q.evidence,d.data_hex
         FROM question q JOIN artifact a ON a.case_id=q.case_id AND a.document=q.subject AND a.digest=q.evidence AND a.version=1
         JOIN allowed_attachment d ON d.document=a.document WHERE q.case_id=? ORDER BY q.subject`,
      )
      .all(caseId);
  } finally {
    seller.close();
  }
  const expected = [
    ["covenant-consent", "covenant-consent"],
    ["extension-certificate", "certificate"],
  ];
  if (questions.length !== 2)
    throw Error("Both approved evidence questions must reach the seller");
  const task = questions[0].review_task;
  for (const [i, q] of questions.entries()) {
    const [subject, id] = expected[i],
      doc = manifest.find((d) => d.id === id);
    if (
      q.subject !== subject ||
      q.review_task !== task ||
      q.status !== "closed" ||
      !doc ||
      doc.owner !== "seller-firm" ||
      doc.sha256 !== q.evidence ||
      hash(Buffer.from(q.data_hex, "hex")) !== q.evidence
    )
      throw Error("The buyer firm must accept both verified seller documents");
  }
  const legal = join(root, "legal/buyerlegal"),
    profile = read(join(legal, "deployment.json"));
  const mount = profile.routes.state.files.find(
    (f) => f.scope === "fs:state" && f.guest_path === "/data",
  );
  if (!mount) throw Error("Missing legal store");
  const db = new DatabaseSync(
    join(resolve(legal, mount.path), "executions.sqlite"),
    { readOnly: true },
  );
  let record;
  try {
    const row = db
      .prepare("SELECT record FROM executions WHERE id=?")
      .get(task);
    if (!row) throw Error("Cannot find the legal review for these questions");
    record = JSON.parse(row.record);
  } finally {
    db.close();
  }
  const release = JSON.parse(
    read(resolve(legal, profile.routes.review.release)).manifest,
  );
  if (
    record.route !== "review" ||
    record.contract !== "buyerlegal.review@1" ||
    record.application_digest !== release.sha256 ||
    record.status !== "completed" ||
    record.actor !== profile.identities.engine.actor ||
    record.tenant !== profile.identities.engine.tenant
  )
    throw Error("The signed legal review must complete");
  const review = JSON.parse(record.output_json),
    input = JSON.parse(record.input_json);
  if (
    review.case_id !== caseId ||
    input.case_id !== caseId ||
    review.phase !== "completed" ||
    ![profile.identities.reviewer.actor, profile.identities.relief?.actor]
      .filter(Boolean)
      .includes(review.reviewer) ||
    review.peer !== profile.identities.peer.actor ||
    review.peer === review.reviewer ||
    review.original !== input.original ||
    review.reviewed === review.original ||
    ![review.original, review.reviewed].every(
      (d) => typeof d === "string" && /^[a-f0-9]{64}$/.test(d),
    )
  )
    throw Error("Missing independent contract countersignature");
  const approved = approvedEnquiries(review.outstanding_enquiries);
  if (
    approved.length !== questions.length ||
    !approved.every(({ subject, question }) =>
      questions.some(
        (row) => row.subject === subject && row.question_text === question,
      ),
    )
  )
    throw Error("The answered questions differ from the countersigned review");
  return {
    task,
    original: review.original,
    reviewed: review.reviewed,
    reviewer: review.reviewer,
    peer: review.peer,
    questions: questions.map(({ subject, revision, evidence }) => ({
      subject,
      revision,
      evidence,
    })),
  };
}

// Each query uses the public CLI. Another authenticated reader can briefly own the host store.
async function readPrivateRecord(dir, application, actor, route, body) {
  for (let attempt = 0; ; attempt++) {
    try {
      return await invokeDelivery(dir, application, actor, route, body);
    } catch (error) {
      if (
        attempt >= 3 ||
        error.stderr?.trim() !== "fastgentic: exclusive resource unavailable"
      )
        throw error;
      await delay(500 * (attempt + 1));
    }
  }
}

export async function pinVisitorRequest(root, role, revision) {
  if (
    !["buyer", "seller"].includes(role) ||
    !Number.isSafeInteger(revision) ||
    revision < 1
  )
    throw Error("Choose a firm and a positive offer revision");
  const legal = legalEvidence(root);
  const coordinator = join(root, "sale/coordinator");
  const sale = new DatabaseSync(join(coordinator, "sql/business.sqlite"), {
    readOnly: true,
  });
  let current;
  try {
    current = sale
      .prepare(
        "SELECT case_id,revision,price_pence FROM active_deal WHERE case_id=? AND revision=?",
      )
      .get(caseId, revision);
  } finally {
    sale.close();
  }
  if (!current) throw Error("This revision is no longer the active deal");
  let material;
  if (role === "buyer") {
    const dir = join(root, "funding/buyerfunding");
    const readiness = await readPrivateRecord(
      dir,
      "buyerfunding",
      "buyer_firm",
      "buyer_readiness",
      { case_id: caseId, revision },
    );
    if (
      readiness.case_id !== caseId ||
      readiness.revision !== revision ||
      readiness.price_pence !== current.price_pence ||
      readiness.status !== "ready" ||
      readiness.verified_sources !== 3 ||
      readiness.required_reviews !== 3 ||
      readiness.cleared_reviews !== 3
    )
      throw Error(
        "The buyer firm must verify all sources and clear its three reviews at the accepted price",
      );
    const privateStore = new DatabaseSync(join(dir, "sql/business.sqlite"), {
      readOnly: true,
    });
    try {
      const sources = privateStore
        .prepare(
          "SELECT source,amount_pence,evidence FROM funding_evidence WHERE case_id=? AND revision=? ORDER BY source",
        )
        .all(caseId, revision);
      const clearances = privateStore
        .prepare(
          "SELECT finding,version,digest,attestation FROM review_clearance WHERE case_id=? AND offer_revision=? ORDER BY finding",
        )
        .all(caseId, revision);
      if (
        sources.length !== 3 ||
        clearances.length !== 3 ||
        !sources.every((r) => /^[a-f0-9]{64}$/.test(r.evidence)) ||
        !clearances.every(
          (r) =>
            /^[a-f0-9]{64}$/.test(r.digest) &&
            /^[a-f0-9]{64}$/.test(r.attestation),
        )
      )
        throw Error("Incomplete private buyer evidence");
      material = [
        current.price_pence,
        sources.map((r) => [r.source, r.amount_pence, r.evidence]),
        clearances.map((r) => [r.finding, r.version, r.digest, r.attestation]),
      ];
    } finally {
      privateStore.close();
    }
  } else {
    const statement = await readPrivateRecord(
      join(root, "seller/sellerfirm"),
      "sellerfirm",
      "seller_firm",
      "read_statement",
      { case_id: caseId },
    );
    if (
      statement.case_id !== caseId ||
      statement.revision !== revision ||
      statement.price !== current.price_pence ||
      !Number.isSafeInteger(statement.proceeds) ||
      statement.proceeds !== statement.price - statement.redemption
    )
      throw Error("The seller needs a reconciled statement for this revision");
    material = [statement.price, statement.redemption, statement.proceeds];
  }
  return pinRequest(
    join(root, "sale/coordinator"),
    role,
    revision,
    hash(
      JSON.stringify([
        "fastgentic.firm-evidence.v1",
        caseId,
        revision,
        role,
        legal,
        material,
      ]),
    ),
  );
}
