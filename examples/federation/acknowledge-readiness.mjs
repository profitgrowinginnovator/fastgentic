// Run only at the receiving firm. The receipt key never leaves that firm.
import { createPrivateKey, createPublicKey, verify, sign } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { read, write } from "../travel/runtime.mjs";
import {
  acknowledgement,
  readinessSchema,
} from "../house-buying/coordinator/readiness-message.mjs";
import { query } from "./price-delivery.mjs";
export function acknowledge(work, role, proof) {
  const app = { buyer: "buyerfunding", seller: "sellerfirm" }[role];
  if (!app) throw Error("Unknown receiving firm");
  const dir = join(work, app),
    config = read(join(dir, "deployment.json")),
    identity = config.identities.legal_peer;
  const keys = identity.scopes.filter((s) => s.startsWith("a2a:signer:"));
  if (keys.length !== 1) throw Error("Missing independent verification key");
  const key = createPublicKey({
    key: {
      kty: "OKP",
      crv: "Ed25519",
      x: Buffer.from(keys[0].slice(11), "hex").toString("base64url"),
    },
    format: "jwk",
  });
  const v = JSON.parse(proof.document);
  if (
    v.schema !== readinessSchema ||
    v.recipient !== identity.tenant ||
    v.expires_ms <= Date.now() ||
    !/^[0-9a-f]{128}$/.test(proof.signature) ||
    !verify(
      null,
      Buffer.from(proof.document),
      key,
      Buffer.from(proof.signature, "hex"),
    )
  )
    throw Error("Invalid or expired readiness notice");
  const row = query(
    join(dir, "sql/business.sqlite"),
    `SELECT p.notice FROM peer_ready p JOIN client_terms t USING(case_id) JOIN client_instruction i USING(case_id,revision) JOIN client_date d USING(case_id,revision)
   WHERE p.case_id=? AND p.notice=? AND i.decision='accept' AND t.revision=json_extract(p.notice,'$[0]') AND t.proposal_id=json_extract(p.notice,'$[1]') AND d.day=json_extract(p.notice,'$[2]')
   AND t.revision=(SELECT max(revision) FROM client_terms WHERE case_id=p.case_id) AND d.sequence=(SELECT max(sequence) FROM client_date WHERE case_id=p.case_id AND revision=t.revision)`,
    v.resource,
    v.payload.notice,
  );
  if (!row) throw Error("No current signed application receipt");
  const receiptKey = createPrivateKey({
    key: readFileSync(join(work, "readiness-receipt.pk8")),
    type: "pkcs8",
    format: "der",
  });
  return {
    signature: sign(
      null,
      Buffer.from(acknowledgement(proof.document)),
      receiptKey,
    ).toString("hex"),
  };
}
standaloneCommand: if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [work, role, notice, out] = process.argv.slice(2);
  write(out, acknowledge(work, role, read(notice)));
}
