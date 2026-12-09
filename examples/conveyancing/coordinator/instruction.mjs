import { createPublicKey, sign, verify } from "node:crypto";
import { join } from "node:path";
import { host } from "./session.mjs";
import { read, sha } from "../../travel/runtime.mjs";
const roles = { buyer: "sarah", seller: "james" };
function message(v) {
  return Buffer.from(
    JSON.stringify([
      "fastgentic.case-instruction@1",
      "coordinator",
      v.case_id,
      v.role,
      v.actor,
      v.decision,
      v.earliest,
      v.latest,
      v.expiry,
    ]),
  );
}
export function instruct(role, case_id, key, earliest, latest) {
  const request = {
    role,
    case_id,
    actor: roles[role],
    decision: "instruct",
    earliest,
    latest,
    expiry: Date.now() + 300000,
  };
  return {
    ...request,
    signature: sign(null, message(request), key).toString("base64"),
  };
}
export async function onboard(dir, v) {
  const registration = read(join(dir, "actors.json"));
  const key = Object.hasOwn(roles, v.role) ? registration[v.role] : null;
  if (
    !key?.enabled ||
    key.actor !== roles[v.role] ||
    key.actor !== v.actor ||
    key.case_id !== v.case_id ||
    v.decision !== "instruct" ||
    !Number.isSafeInteger(v.earliest) ||
    !Number.isSafeInteger(v.latest) ||
    v.earliest > v.latest ||
    !Number.isSafeInteger(v.expiry) ||
    v.expiry <= Date.now() ||
    !verify(null, message(v), key.publicKey, Buffer.from(v.signature, "base64"))
  )
    throw Error("Denied instruction");
  const op = "instruct_" + v.role;
  const r = await host(dir, "run", v.role, op, "coordinator." + op + "@1", {
    case_id: v.case_id,
    actor: v.actor,
    fingerprint: sha(
      createPublicKey(key.publicKey).export({ type: "spki", format: "der" }),
    ),
    instruction: sha(message(v)),
    earliest: v.earliest,
    latest: v.latest,
  });
  if (r.status !== "completed") throw Error("Instruction failed: " + r.failure);
  return JSON.parse(r.output_json);
}
