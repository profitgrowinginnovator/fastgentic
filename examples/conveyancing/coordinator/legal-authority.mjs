import {
  originatingProposal,
  verifyAcknowledgement,
} from "./readiness-authority.mjs";
// Case-specific legal decisions bind to an immutable date, ledger and firm evidence.
import { createPublicKey, randomUUID, sign, verify } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { read, sha } from "../../travel/runtime.mjs";
import { host } from "./session.mjs";
const roles = { buyer: "buyer_lawyer", seller: "seller_lawyer" };
import {
  legalAuthorityFormat as format,
  consentMessage,
} from "./consent-message.mjs";
export function dossier(case_id, revision, due_day, ledger, firmEvidence) {
  const fields = [
    "lender",
    "buyer",
    "deposit",
    "fees",
    "redemption",
    "proceeds",
  ];
  if (
    typeof case_id !== "string" ||
    ![revision, due_day, ...fields.map((k) => ledger[k])].every(
      Number.isSafeInteger,
    ) ||
    !/^[a-f0-9]{64}$/.test(firmEvidence)
  )
    throw Error("Invalid dossier");
  return sha(
    Buffer.from(
      JSON.stringify([
        format,
        case_id,
        revision,
        due_day,
        ...fields.map((k) => ledger[k]),
        firmEvidence,
      ]),
    ),
  );
}
function bytes(v) {
  return Buffer.from(consentMessage(v));
}
export function consent(role, actor, case_id, revision, due_day, digest, key) {
  const v = {
    role,
    actor,
    audience: "coordinator",
    case_id,
    revision,
    due_day,
    dossier: digest,
    event: randomUUID(),
    expiry: Date.now() + 300000,
  };
  return { ...v, signature: sign(null, bytes(v), key).toString("base64") };
}
export async function accept(
  dir,
  v,
  firmEvidence,
  invoke = async (actor, route, input) => {
    const result = await host(
      dir,
      "run",
      actor,
      route,
      "coordinator." + route + "@1",
      input,
    );
    if (result.status !== "completed")
      throw Error("Legal authorisation failed: " + result.failure);
    return JSON.parse(result.output_json);
  },
) {
  if (!Object.hasOwn(roles, v.role)) throw Error("Denied");
  const registry = read(join(dir, "legal-keys.json"));
  const a = registry[v.role];
  if (
    !a?.enabled ||
    a.actor !== v.actor ||
    a.case_id !== v.case_id ||
    v.audience !== "coordinator" ||
    !Number.isSafeInteger(v.expiry) ||
    v.expiry <= Date.now() ||
    !Number.isSafeInteger(v.revision) ||
    !Number.isSafeInteger(v.due_day) ||
    !/^[a-f0-9-]{36}$/.test(v.event) ||
    typeof v.signature !== "string"
  )
    throw Error("Denied");
  const key = createPublicKey(a.publicKey),
    other = createPublicKey(
      registry[v.role === "buyer" ? "seller" : "buyer"].publicKey,
    );
  if (
    key.asymmetricKeyType !== "ed25519" ||
    key.equals(other) ||
    !verify(null, bytes(v), key, Buffer.from(v.signature, "base64"))
  )
    throw Error("Denied");
  // Read the coordinator's own projection. No firm-private store is mounted here.
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  let ledger;
  try {
    ledger = db
      .prepare(
        "SELECT s.*,c.due_day FROM settlement s JOIN completion_calendar c USING(case_id,revision) JOIN active_deal d USING(case_id,revision) WHERE s.case_id=? AND s.revision=?",
      )
      .get(v.case_id, v.revision);
  } finally {
    db.close();
  }
  if (
    !ledger ||
    ledger.due_day !== v.due_day ||
    dossier(v.case_id, v.revision, v.due_day, ledger, firmEvidence) !==
      v.dossier
  )
    throw Error("Denied stale dossier");
  if (registry.readiness) {
    const counterparty = v.role === "buyer" ? "seller" : "buyer";
    verifyAcknowledgement(
      v,
      originatingProposal(dir, v.case_id, v.revision),
      a.publicKey,
      registry.readiness[counterparty],
    );
  }
  const journal = new DatabaseSync(join(dir, "legal-decisions.sqlite"));
  try {
    journal.exec(
      "CREATE TABLE IF NOT EXISTS decision(event TEXT PRIMARY KEY,actor TEXT NOT NULL,message TEXT NOT NULL,signature TEXT NOT NULL,receipt TEXT) STRICT",
    );
    const encoded = bytes(v).toString();
    journal
      .prepare(
        "INSERT INTO decision VALUES (?,?,?,?,NULL) ON CONFLICT DO NOTHING",
      )
      .run(v.event, v.actor, encoded, v.signature);
    const old = journal
      .prepare("SELECT * FROM decision WHERE event=?")
      .get(v.event);
    if (old.message !== encoded || old.signature !== v.signature)
      throw Error("Denied conflicting event");
    if (old.receipt) return JSON.parse(old.receipt);
    const route = v.role + "_legal",
      actor = roles[v.role];
    const input = {
      case_id: v.case_id,
      revision: v.revision,
      evidence: v.dossier,
      ...(registry.readiness ? { expires: v.expiry } : {}),
    };
    const output = await invoke(actor, route, input);
    if (
      output?.case_id !== v.case_id ||
      output.revision !== v.revision ||
      output.kind !== route ||
      output.evidence !== v.dossier
    )
      throw Error("Invalid legal authority receipt");
    journal
      .prepare("UPDATE decision SET receipt=? WHERE event=?")
      .run(JSON.stringify(output), v.event);
    return output;
  } finally {
    journal.close();
  }
}
