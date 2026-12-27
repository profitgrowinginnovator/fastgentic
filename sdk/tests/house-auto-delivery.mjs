// Read-only observer. The native supervisor owns the separate signed receiver.
import { createHash, createPublicKey, verify } from "node:crypto";
import { join } from "node:path";
import { readFileSync, existsSync } from "node:fs";
import assert from "node:assert/strict";

const hash = (value) => createHash("sha256").update(value).digest("hex");
export async function observeDelivery(cwd, a, db, confirm) {
  const read = (name) => readFileSync(join(cwd, name), "utf8");
  const { listen } = JSON.parse(read("listen.json"));
  assert.match(listen, /^127\.0\.0\.1:\d{4,5}$/);
  const task = a.subject.task;
  const inbox = join("inbox", hash(JSON.stringify([a.recipient, task])));
  assert(!existsSync(join(cwd, inbox)));
  const stored = db.prepare(
    "SELECT acknowledgment,digest FROM delivery_receipt WHERE task=?",
  );
  assert.equal(stored.get(task), undefined);
  const ready = JSON.parse(readFileSync(join(cwd, "../../receiver.ready")));
  assert.deepEqual(ready, { ready: true, port: Number(listen.split(":")[1]) });
  await confirm();
  verifyDelivery(cwd, a, db);
}

export function verifyDelivery(
  cwd,
  a,
  db,
  publicKeyFile = join(cwd, "receiver-key"),
) {
  const read = (name) => readFileSync(join(cwd, name), "utf8");
  const task = a.subject.task;
  const inbox = join("inbox", hash(JSON.stringify([a.recipient, task])));
  const stored = db.prepare(
    "SELECT acknowledgment,digest FROM delivery_receipt WHERE task=?",
  );
  const row = stored.get(task);
  assert(row, "No verified delivery was committed");
  const { approval, countersignature, ack } = JSON.parse(read(inbox));
  assert.equal(row.acknowledgment, JSON.stringify(ack));
  assert.equal(row.digest, hash(row.acknowledgment));
  const key = readFileSync(publicKeyFile, "utf8").trim();
  const publicKey = createPublicKey({
    format: "jwk",
    key: {
      kty: "OKP",
      crv: "Ed25519",
      x: Buffer.from(key, "hex").toString("base64url"),
    },
  });
  assert(
    verify(
      null,
      Buffer.from(ack.document),
      publicKey,
      Buffer.from(ack.signature, "hex"),
    ),
  );
  const proof = db.prepare(
    "SELECT proof FROM signature_receipt WHERE task=? AND actor=?",
  );
  assert.equal(approval, proof.get(task, a.author).proof);
  assert.equal(countersignature, proof.get(task, a.peer).proof);
  assert.deepEqual(JSON.parse(ack.document), {
    schema: "artifact.received@1",
    message_id: task,
    recipient: a.tenant,
    resource: a.subject.resource,
    expires_ms: a.expires_ms,
    payload: {
      receiver: a.recipient,
      receiver_key: key,
      approval_sha256: hash(approval),
      countersignature_sha256: hash(countersignature),
    },
  });
  assert.equal(
    db.prepare("SELECT task FROM pending_delivery WHERE task=?").get(task),
    undefined,
  );
  console.log("Automatic receipt verified", a.subject.format, row.digest);
}
