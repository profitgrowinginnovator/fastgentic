import { isExecutionId } from "./execution-id.mjs";
import { createHash, createPublicKey, verify } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { consentMessage } from "./consent-message.mjs";
import { acknowledgement, readinessMessage } from "./readiness-message.mjs";
export function originatingProposal(dir, caseId, revision) {
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    const row = db
      .prepare(
        "SELECT p.proposal_id FROM peer_offer_source p JOIN active_deal d USING(case_id,revision,price_pence) WHERE d.case_id=? AND d.revision=?",
      )
      .get(caseId, revision);
    if (!row || !isExecutionId(row.proposal_id))
      throw Error("No matching originating buyer proposal");
    return row.proposal_id;
  } finally {
    db.close();
  }
}
export function verifyAcknowledgement(v, proposal, lawyerKey, receiptKey) {
  const expected = readinessMessage(
    v,
    proposal,
    createHash("sha256").update(consentMessage(v)).digest("hex"),
  );
  const origin = createPublicKey(lawyerKey),
    receiver = createPublicKey(receiptKey);
  if (
    origin.asymmetricKeyType !== "ed25519" ||
    receiver.asymmetricKeyType !== "ed25519" ||
    origin.equals(receiver) ||
    v.peer_readiness?.document !== expected ||
    !/^[a-f0-9]{128}$/.test(v.peer_readiness.signature) ||
    !/^[a-f0-9]{128}$/.test(v.peer_ack?.signature) ||
    !verify(
      null,
      Buffer.from(expected),
      origin,
      Buffer.from(v.peer_readiness.signature, "hex"),
    ) ||
    !verify(
      null,
      Buffer.from(acknowledgement(expected)),
      receiver,
      Buffer.from(v.peer_ack.signature, "hex"),
    )
  )
    throw Error("Missing or invalid counterparty readiness acknowledgement");
}
