// Synthetic test only. Replay verified fixture proofs to a new isolated
// receiver. Never use an enrolled business endpoint or a production store.
import assert from "node:assert/strict";
import { createHash, createPublicKey, sign, verify } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { verifyReceipt } from "./house-signature-proofs.mjs";
const [source, root, phase, sale] = process.argv.slice(2);
assert(["initial", "restart", "discard"].includes(phase));
const dir = join(root, "session/workspace/receiver");
const read = (file) => readFileSync(join(dir, file), "utf8");
const { listen, key, token } = JSON.parse(
  sale ? readFileSync(join(source, "client.json")) : read("client.json"),
);
assert.match(listen, /^127\.0\.0\.1:\d{4,5}$/);
assert.deepEqual(JSON.parse(read("../../receiver.ready")), {
  ready: true,
  port: Number(listen.split(":")[1]),
});
const pub = read("receiver-key").trim();
const verifier = createPublicKey({
  format: "jwk",
  key: {
    kty: "OKP",
    crv: "Ed25519",
    x: Buffer.from(pub, "hex").toString("base64url"),
  },
});
const fixtures = JSON.parse(read("identity/assignments.json"));
assert.deepEqual(
  fixtures.map((a) => a.subject.format),
  ["docx", "pmd"],
);
const digest = (s) => createHash("sha256").update(s).digest("hex");
const invoice = fixtures.every(
  (a) => a.subject.resource === "invoice-723" && a.tenant === "payables",
);
const vectors = invoice
  ? JSON.parse(readFileSync(join(source, "proofs.json")))
  : null;
const db = invoice
  ? null
  : new DatabaseSync(
      sale
        ? join(sale, "workspace/project/sql/business.sqlite")
        : join(source, "session/workspace/project/sql/business.sqlite"),
      { readOnly: true },
    );
const proof = invoice
  ? { get: (task, actor) => vectors[task][actor] }
  : db.prepare(
      "SELECT proof,digest FROM signature_receipt WHERE task=? AND actor=?",
    );
const inbox = () => readdirSync(join(dir, "inbox")).sort();
assert.equal(inbox().length, phase === "restart" ? 2 : 0);
async function exchange(data, messageId, denied = false) {
  const payload = JSON.stringify({
    jsonrpc: "2.0",
    id: 1,
    method: "SendMessage",
    params: { message: { role: "ROLE_USER", messageId, parts: [{ data }] } },
  });
  for (let attempt = 0; attempt < 50; attempt++) {
    try {
      const result = await fetch("http://" + listen + "/rpc", {
        method: "POST",
        redirect: "error",
        headers: {
          authorization: "Bearer " + (denied ? "0".repeat(64) : token),
          "a2a-version": "1.0",
          "content-type": "application/json",
        },
        body: payload,
        signal: AbortSignal.timeout(60000),
      });
      if (denied) {
        await result.body?.cancel();
        assert.equal(result.status, 403);
        return;
      }
      assert.equal(result.status, 200);
      if (phase === "discard") {
        // Simulate a sender losing the reply after the peer has committed.
        await result.body.cancel();
        return;
      }
      return await result.json();
    } catch (error) {
      if (error.cause?.code !== "ECONNREFUSED") throw error;
      await new Promise((done) => setTimeout(done, 100));
    }
  }
  throw Error("No accepting receiver");
}
try {
  for (const a of fixtures) {
    const task = a.subject.task;
    const first = proof.get(task, a.author),
      second = proof.get(task, a.peer);
    if (!invoice) {
      verifyReceipt(a, "author", first);
      verifyReceipt(a, "peer", second, first);
    }
    const envelope = {
      schema: "artifact.delivery@1",
      resource: a.subject.resource,
      recipient: a.recipient,
      expires_ms: a.expires_ms,
    };
    const document = JSON.stringify({
      ...envelope,
      message_id: task,
      payload: { approval: first.proof, countersignature: second.proof },
    });
    const data = {
      ...envelope,
      payload: {
        document,
        signature: sign(null, Buffer.from(document), key).toString("hex"),
      },
    };
    const name = "inbox/" + digest(JSON.stringify([a.recipient, task]));
    const original = phase === "restart" ? read(name) : null;
    const before = inbox();
    await exchange(data, task, true);
    assert.deepEqual(inbox(), before);
    if (original !== null) assert.equal(read(name), original);
    console.log(phase, a.subject.format, "foreign transport refused");
    const result = await exchange(data, task);
    if (phase === "discard") {
      assert.ok(read(name));
      console.log(
        phase,
        a.subject.format,
        "receipt persisted without sender acknowledgement",
      );
      continue;
    }
    assert.equal(result.error, undefined);
    const ack = result.result.message.parts[0].data;
    assert(
      verify(
        null,
        Buffer.from(ack.document),
        verifier,
        Buffer.from(ack.signature, "hex"),
      ),
    );
    assert.deepEqual(JSON.parse(ack.document), {
      schema: "artifact.received@1",
      resource: a.subject.resource,
      recipient: a.tenant,
      message_id: task,
      expires_ms: a.expires_ms,
      payload: {
        receiver: a.recipient,
        receiver_key: pub,
        approval_sha256: first.digest,
        countersignature_sha256: second.digest,
      },
    });
    const stored = read(name);
    assert.deepEqual(JSON.parse(stored).ack, ack);
    if (original !== null) assert.equal(stored, original);
    assert.equal((await exchange(data, task + "-wrong")).error.code, -32602);
    assert.equal(read(name), stored);
    console.log(phase, a.subject.format, "verified, changed ID refused");
  }
  assert.equal(inbox().length, 2);
} finally {
  db?.close();
}
