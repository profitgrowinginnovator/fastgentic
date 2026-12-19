// Test-only A2A transport and independent inbox observer. The signed
// sender runs inside the live workspace. No access to participant invitations.
// The recipient deployment has its own trust root and cannot open the sender DB.
import { spawn } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { sign, createPublicKey, createHash, verify } from "node:crypto";
import assert from "node:assert/strict";
import { verifyReceipt } from "./house-signature-proofs.mjs";
const [root, cwd, host] = process.argv.slice(2);
const {
  listen,
  key: transportKey,
  token,
} = JSON.parse(readFileSync(join(cwd, "client.json")));
assert.match(listen, /^127\.0\.0\.1:\d{4,5}$/);
async function exchange(data, messageId) {
  const worker = spawn(
    host,
    ["run", "deployment.json", "sender", "a2a", "adapter.a2a@1", "listen.json"],
    { cwd, timeout: 100000, stdio: ["ignore", "ignore", "inherit"] },
  );
  const exit = new Promise((resolve, reject) => {
    worker.once("error", reject);
    worker.once("exit", resolve);
  });
  const request = JSON.stringify({
    jsonrpc: "2.0",
    id: 1,
    method: "SendMessage",
    params: { message: { role: "ROLE_USER", messageId, parts: [{ data }] } },
  });
  try {
    const signal = AbortSignal.timeout(90000);
    for (let i = 0; i < 300; i++) {
      if (worker.exitCode !== null)
        throw Error("Receiver exited before delivery");
      try {
        const reply = await fetch("http://" + listen + "/rpc", {
          method: "POST",
          redirect: "error",
          headers: {
            authorization: "Bearer " + token,
            "a2a-version": "1.0",
            "content-type": "application/json",
          },
          body: request,
          signal,
        });
        assert.equal(reply.status, 200);
        const response = await reply.json();
        assert.equal(response.id, 1);
        assert.equal(await exit, 0);
        return response;
      } catch (error) {
        // Only retry when the socket was never opened. A lost reply needs reconciliation.
        if (error.cause?.code !== "ECONNREFUSED") throw error;
        await new Promise((done) => setTimeout(done, 200));
      }
    }
    throw Error("Receiver did not start");
  } finally {
    if (worker.exitCode === null) worker.kill();
    await exit;
  }
}
const workspace = join(root, "session/workspace"),
  source = join(workspace, "project");
const entries = JSON.parse(readFileSync(join(source, "public-signers.json")));
const receiver = readFileSync(join(cwd, "receiver-key"), "utf8").trim();
const verifier = createPublicKey({
  format: "jwk",
  key: {
    kty: "OKP",
    crv: "Ed25519",
    x: Buffer.from(receiver, "hex").toString("base64url"),
  },
});
// The test client can request an assigned pair and return a receipt. It
// cannot mark a delivery complete. The signed workflow rechecks both proofs.
const url = new URL(readFileSync(join(root, "url"), "utf8").trim());
assert.equal(url.protocol, "http:");
assert.equal(url.hostname, "127.0.0.1");
const post = (route, bearer, input) =>
  fetch(new URL(route, url), {
    method: "POST",
    redirect: "error",
    headers: {
      Authorization: "Bearer " + bearer,
      "Content-Type": "application/json",
    },
    body: JSON.stringify(input),
    signal: AbortSignal.timeout(185000),
  });
async function send(route, input) {
  const invitation = readFileSync(
    join(source, "delivery-client", "delegate"),
    "utf8",
  ).trim();
  const token = await post("/local-access-token", invitation, {});
  assert.equal(token.status, 200);
  return post(route, (await token.json()).access_token, input);
}
const pathFor = (name) => "/invoke/receipt_delivery." + name;
async function invoke(name, input) {
  let route = pathFor(name);
  for (let i = 0; i <= 8; i++) {
    const response = await send(route, input);
    assert.equal(response.status, 200, name);
    const result = await response.json();
    if (i) assert.equal(result.execution, input.execution);
    if (result.status === "completed") return JSON.parse(result.output_json);
    assert.equal(result.status, "runnable", name);
    route = "/resume";
    input = { execution: result.execution, revision: result.revision };
  }
  throw Error("Delivery workflow exceeded step budget");
}
const hash = (value) => createHash("sha256").update(value).digest("hex");
for (const a of entries) {
  assert.notEqual(receiver, a.peer_key);
  assert.notEqual(receiver, a.author_key);
  const query = { case_id: a.subject.resource, task: a.subject.task };
  const pair = await invoke("delivery_pair", query);
  assert.equal(pair.tenant, a.tenant);
  assert.equal(pair.actor, a.peer);
  const first = { proof: pair.approval, digest: hash(pair.approval) },
    second = {
      proof: pair.countersignature,
      digest: hash(pair.countersignature),
    };
  verifyReceipt(a, "peer", second, first);
  const input = {
    task: a.subject.task,
    approval: first.proof,
    countersignature: second.proof,
  };
  const envelope = {
    schema: "artifact.delivery@1",
    resource: a.subject.resource,
    recipient: a.recipient,
    expires_ms: a.expires_ms,
  };
  const document = JSON.stringify({
    ...envelope,
    message_id: input.task,
    payload: { approval: first.proof, countersignature: second.proof },
  });
  const data = {
    ...envelope,
    payload: {
      document,
      signature: sign(null, Buffer.from(document), transportKey).toString(
        "hex",
      ),
    },
  };
  const deliver = async () => {
    const response = await exchange(data, input.task);
    assert.equal(response.error, undefined);
    return response.result.message.parts[0].data;
  };
  const key = createHash("sha256")
    .update(JSON.stringify([a.recipient, input.task]))
    .digest("hex");
  // Simulate the sender losing the response after receiver commit. The
  // independent test observer checks the durable outcome before retrying.
  await deliver();
  const stored = JSON.parse(readFileSync(join(cwd, "inbox", key)));
  assert.equal(stored.approval, first.proof);
  assert.equal(stored.countersignature, second.proof);
  const ack = stored.ack;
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
    message_id: a.subject.task,
    expires_ms: a.expires_ms,
    payload: {
      receiver: a.recipient,
      receiver_key: receiver,
      approval_sha256: first.digest,
      countersignature_sha256: second.digest,
    },
  });
  assert.deepEqual(await invoke("delivery_pair", query), pair);
  const recovered = await deliver();
  assert.deepEqual(recovered, ack);
  assert.equal(
    (await exchange(data, input.task + "-wrong")).error.code,
    -32602,
  );
  assert.deepEqual(JSON.parse(readFileSync(join(cwd, "inbox", key))), {
    approval: first.proof,
    countersignature: second.proof,
    ack,
  });
  const acknowledgment = JSON.stringify(recovered);
  const confirmed = await invoke("accept_delivery", {
    ...query,
    acknowledgment,
  });
  assert.deepEqual(confirmed, { recorded: true, digest: hash(acknowledgment) });
  console.log(
    a.subject.format,
    "independent receipt and restart verified",
    key,
  );
}
assert.equal(readdirSync(join(cwd, "inbox")).length, entries.length);
