// Independent verifier. Accept only public assignment data and detached proofs.
// Never load private provider volumes here.
import { createPublicKey, verify, createHash } from "node:crypto";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const sha = (data) => createHash("sha256").update(data).digest("hex");
export function verifyReceipt(a, side, row, previous) {
  assert.ok(["author", "peer"].includes(side));
  assert.notEqual(a.author, a.peer);
  assert.notEqual(a.author_key, a.peer_key);
  assert.ok(["docx", "pmd"].includes(a.subject.format));
  for (const revision of ["original", "reviewed"]) {
    const folder = a.subject.format === "docx" ? "buyerlegal" : "signing";
    const file = new URL(
      "../../examples/house-buying/" +
        folder +
        "/documents/" +
        revision +
        "." +
        a.subject.format,
      import.meta.url,
    );
    assert.equal(sha(readFileSync(file)), a.subject[revision]);
  }
  assert.equal(row.digest, sha(row.proof));
  const { signature, document } = JSON.parse(row.proof);
  assert.match(signature, /^[0-9a-f]{128}$/);
  const key = createPublicKey({
    format: "jwk",
    key: {
      kty: "OKP",
      crv: "Ed25519",
      x: Buffer.from(a[side + "_key"], "hex").toString("base64url"),
    },
  });
  assert(
    verify(null, Buffer.from(document), key, Buffer.from(signature, "hex")),
  );
  const payload = {
    subject: a.subject,
    tenant: a.tenant,
    author: a.author,
    peer: a.peer,
    author_key: a.author_key,
    peer_key: a.peer_key,
  };
  if (side === "peer") {
    verifyReceipt(a, "author", previous);
    payload.prior_sha256 = previous.digest;
  }
  assert.deepEqual(JSON.parse(document), {
    schema:
      side === "peer" ? "artifact.countersigned@1" : "artifact.approved@1",
    message_id: a.subject.task,
    recipient: a.recipient,
    resource: a.subject.resource,
    expires_ms: a.expires_ms,
    payload,
  });
}
