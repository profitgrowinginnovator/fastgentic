// Local firm-to-firm handoff. The receiver gets only the countersigned question and task reference.
import { createPrivateKey } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { read } from "../../travel/runtime.mjs";
import { host } from "../deploy.mjs";
import { deliver, request } from "../sellerfirm/inbox.mjs";
import { pairSigner } from "./pair-signer.mjs";

const caseId = "FG-CONV-001",
  authority = {
    enabled: true,
    sender: "buyer-firm",
    audience: "willow-seller-firm",
    case_id: caseId,
  };
export function approvedEnquiries(questions) {
  if (
    !Array.isArray(questions) ||
    questions.length < 1 ||
    questions.length > 2 ||
    questions.some(
      (q) => typeof q !== "string" || !q.trim() || Buffer.byteLength(q) > 512,
    ) ||
    (questions.length === 2 && !/^Covenant consent: \S/.test(questions[1]))
  )
    throw Error(
      "Expected an approved extension enquiry and an optional covenant consent enquiry",
    );
  return questions.map((question, i) => ({
    subject: i === 0 ? "extension-certificate" : "covenant-consent",
    question,
  }));
}
export function pairEnquiry(buyer, seller) {
  pairSigner(
    join(buyer, "enquiry-signer.pk8"),
    join(seller, "enquiry-authority.json"),
    authority,
  );
}
export function approvedReviewEnquiries(buyer, task) {
  if (!/^(?:local|resident)-[0-9]+-[0-9]+$/.test(task))
    throw Error("Supply the original contract-review execution receipt");
  const profile = read(join(buyer, "deployment.json")),
    mount = profile.routes.state.files.find(
      (f) => f.scope === "fs:state" && f.guest_path === "/data",
    );
  if (!mount) throw Error("Missing buyer-firm execution store");
  const db = new DatabaseSync(join(mount.path, "executions.sqlite"), {
    readOnly: true,
  });
  let record;
  try {
    const row = db
      .prepare("SELECT record FROM executions WHERE id=?")
      .get(task);
    if (row) record = JSON.parse(row.record);
  } finally {
    db.close();
  }
  if (
    record?.status !== "completed" ||
    record?.route !== "review" ||
    record.contract !== "buyerlegal.review@1" ||
    record.application_digest !==
      JSON.parse(read(profile.routes.review.release).manifest).sha256 ||
    record.actor !== profile.identities.engine.actor ||
    record.tenant !== profile.identities.engine.tenant
  )
    throw Error("Expected a completed buyer-firm contract review");
  const input = JSON.parse(record.input_json),
    review = JSON.parse(record.output_json);
  if (
    input.case_id !== caseId ||
    review.case_id !== caseId ||
    review.phase !== "completed" ||
    ![profile.identities.reviewer.actor, profile.identities.relief?.actor]
      .filter(Boolean)
      .includes(review.reviewer) ||
    review.peer !== profile.identities.peer.actor ||
    review.peer === review.reviewer ||
    review.original !== input.original ||
    !/^[a-f0-9]{64}$/.test(review.reviewed) ||
    review.reviewed === review.original
  )
    throw Error("Missing independent approval for this contract version");
  const enquiries = approvedEnquiries(review.outstanding_enquiries);
  if (!Number.isSafeInteger(input.deadline) || input.deadline <= Date.now())
    throw Error("The approved review has expired");
  return { case_id: caseId, enquiries, deadline: input.deadline };
}
export async function transferEnquiry(
  buyer,
  seller,
  task,
  run = async (actor, route, body) => {
    const r = await host(
      seller,
      "run",
      actor,
      route,
      "sellerfirm." + route + "@1",
      body,
    );
    if (r.status !== "completed")
      throw Error("Seller inbox rejected the signed enquiry");
    return JSON.parse(r.output_json);
  },
  received,
) {
  const { enquiries, deadline } = approvedReviewEnquiries(buyer, task);
  const key = createPrivateKey({
    key: readFileSync(join(buyer, "enquiry-signer.pk8")),
    format: "der",
    type: "pkcs8",
  });
  let receipt;
  for (const { subject, question } of enquiries) {
    if (received?.has(subject)) {
      const row = received.get(subject);
      if (row.review_task !== task || row.question_text !== question)
        throw Error(
          "An existing seller enquiry belongs to another signed review",
        );
      continue;
    }
    receipt = await deliver(
      seller,
      run,
      request(caseId, subject, question, task, deadline, key),
    );
  }
  return receipt;
}
