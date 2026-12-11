// A firm receives a lawyer-signed commitment. Its own records determine whether to acknowledge it.
import { appendFileSync, writeFileSync } from "node:fs";
import { generateKeyPairSync, createPublicKey } from "node:crypto";
import { join } from "node:path";
import { read } from "../travel/runtime.mjs";
import { firmInbox, provisionConnection } from "./seller-inbox.mjs";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";
const address = { buyer: "127.0.0.1:49555", seller: "127.0.0.1:49556" };
import { readinessSchema } from "../conveyancing/coordinator/readiness-message.mjs";
export function readinessBinding(role, application) {
  const peer = role === "buyer" ? "seller" : "buyer";
  return {
    target: "peer_ready",
    contract: application + ".peer_ready@1",
    structured: {
      signed: true,
      peer: peer + "-firm",
      schema: readinessSchema,
      resource: "FG-CONV-001",
      resource_field: "case_id",
    },
    discovery: {
      name: "Legal readiness receipt",
      description:
        "Acknowledge the appointed counterparty’s signed readiness for the current terms.",
      version: "1",
    },
  };
}
export function configureReadiness(work, inbox, caps, ids, role, registryPath) {
  if (!registryPath) return;
  const peer = role === "buyer" ? "seller" : "buyer";
  const registry = read(registryPath);
  const signer = registry[peer];
  const key = createPublicKey(signer.publicKey);
  if (
    !signer.enabled ||
    signer.case_id !== "FG-CONV-001" ||
    signer.actor !== peer + "-lawyer" ||
    key.asymmetricKeyType !== "ed25519" ||
    key.equals(createPublicKey(registry[role].publicKey))
  )
    throw Error("Invalid independent legal authority");
  const scope =
    "a2a:signer:" +
    Buffer.from(key.export({ format: "jwk" }).x, "base64url").toString("hex");
  const entry = firmInbox({
    tenant: inbox.identity.tenant,
    permissions: [scope, ...caps.peer_ready.permissions],
    address: address[role],
    peer: peer + "-firm",
    target: "peer_ready",
    route: "legal_peer",
    folder: role + "-infrastructure",
  });
  Object.assign(inbox.infrastructure.routes, entry.infrastructure.routes);
  ids.legal_peer = entry.identity;
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  writeFileSync(
    join(work, "readiness-receipt.pk8"),
    privateKey.export({ type: "pkcs8", format: "der" }),
    { flag: "wx", mode: 0o600 },
  );
  writeFileSync(
    join(work, "readiness-receipt.pub"),
    publicKey.export({ type: "spki", format: "pem" }),
    { flag: "wx", mode: 0o600 },
  );
  provisionConnection(join(work, "legal-peer.json"), entry.connection);
}
export function installReadiness(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE peer_ready(case_id TEXT NOT NULL, notice TEXT NOT NULL UNIQUE, PRIMARY KEY(case_id,notice)) STRICT;
CREATE TRIGGER preserve_signed_day BEFORE INSERT ON client_date WHEN EXISTS(
 SELECT 1 FROM peer_ready WHERE case_id=NEW.case_id AND json_extract(notice,'$[0]')=NEW.revision
 AND json_extract(notice,'$[2]')<>NEW.day AND json_extract(notice,'$[4]')>unixepoch('subsec')*1000)
BEGIN SELECT RAISE(ABORT,'A current peer readiness acknowledgement fixes the agreed day'); END;
CREATE TRIGGER preserve_signed_terms BEFORE INSERT ON client_terms WHEN EXISTS(
 SELECT 1 FROM peer_ready WHERE case_id=NEW.case_id AND json_extract(notice,'$[0]')<NEW.revision
 AND json_extract(notice,'$[4]')>unixepoch('subsec')*1000)
BEGIN SELECT RAISE(ABORT,'A current peer readiness acknowledgement fixes the price revision'); END;
`,
  );
  // The signed statement's payload contains only [revision, originating offer, agreed day, commitment, expiry].
  const current = `SELECT 1 FROM client_terms t JOIN client_instruction i USING(case_id,revision) JOIN client_date d USING(case_id,revision)
WHERE t.case_id=?1 AND i.decision='accept' AND t.revision=(SELECT max(revision) FROM client_terms WHERE case_id=?1)
AND d.sequence=(SELECT max(sequence) FROM client_date WHERE case_id=?1 AND revision=t.revision)
AND json_type(?2)='array' AND json_array_length(?2)=5 AND json_type(?2,'$[4]')='integer'
AND json_extract(?2,'$[4]') BETWEEN unixepoch('subsec')*1000+1 AND unixepoch('subsec')*1000+300000 AND json_type(?2,'$[0]')='integer' AND t.revision=json_extract(?2,'$[0]')
AND json_type(?2,'$[1]')='text' AND t.proposal_id=json_extract(?2,'$[1]') AND json_type(?2,'$[2]')='integer' AND d.day=json_extract(?2,'$[2]')
AND json_type(?2,'$[3]')='text' AND length(json_extract(?2,'$[3]'))=64 AND json_extract(?2,'$[3]') NOT GLOB '*[^0-9a-f]*'`;
  recordInstaller(stage, records, "peer_ready", "case_id", {
    case_id: "text",
    notice: "text",
    ok: "integer",
  })(
    "peer_ready",
    ["case_id", "notice"],
    ["ok"],
    [
      [
        "write",
        `INSERT INTO peer_ready SELECT ?1,?2 WHERE EXISTS(${current}) ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT (EXISTS(SELECT 1 FROM peer_ready WHERE case_id=?1 AND notice=?2) AND EXISTS(${current})) ok`,
      ],
    ],
    "pr",
  );
}
