// An authorised buyer conveyancer sends a task-bound, time-limited evidence request.
import { sign, verify } from "node:crypto";
import { join } from "node:path";
import { read } from "../../travel/runtime.mjs";
const format = "fastgentic.enquiry@1";
function bytes(v) {
  return Buffer.from(
    JSON.stringify([
      format,
      v.sender,
      v.audience,
      v.case_id,
      v.subject,
      v.question_text,
      v.review_task,
      v.deadline,
    ]),
  );
}
export function request(
  case_id,
  subject,
  question_text,
  review_task,
  deadline,
  key,
) {
  const v = {
    sender: "buyer-firm",
    audience: "willow-seller-firm",
    case_id,
    subject,
    question_text,
    review_task,
    deadline,
  };
  return { ...v, signature: sign(null, bytes(v), key).toString("base64") };
}
export async function deliver(dir, run, v) {
  const a = read(join(dir, "enquiry-authority.json"));
  if (
    !a.enabled ||
    v.sender !== a.sender ||
    v.audience !== a.audience ||
    v.case_id !== a.case_id ||
    !Number.isSafeInteger(v.deadline) ||
    Date.now() >= v.deadline ||
    typeof v.signature !== "string" ||
    !verify(null, bytes(v), a.key, Buffer.from(v.signature, "base64"))
  )
    throw Error("Denied enquiry");
  const { case_id, subject, question_text, review_task, deadline } = v;
  return run("buyer", "raise_enquiry", {
    case_id,
    subject,
    question_text,
    review_task,
    deadline,
  });
}
