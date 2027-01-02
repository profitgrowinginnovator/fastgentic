// Read-only observer. The native supervisor owns the separate signed receiver.
import { createHash, createPublicKey, verify } from "node:crypto";
import { join } from "node:path";
import { readFileSync, existsSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";

const hash = (value) => createHash("sha256").update(value).digest("hex");
export async function observeDelivery(cwd, a, db, confirm) {
  const read = (name) => readFileSync(join(cwd, name), "utf8");
  const { listen } = JSON.parse(read("listen.json"));
  assert.match(listen, /^127\.0\.0\.1:\d{4,5}$/);
  const task = a.subject.task;
  const inbox = join("inbox", hash(JSON.stringify([a.recipient, task])));
  assert(!existsSync(join(cwd, inbox)));
  const ready = JSON.parse(readFileSync(join(cwd, "../../receiver.ready")));
  assert.deepEqual(ready, { ready: true, port: Number(listen.split(":")[1]) });
  await confirmAndObserve(cwd, a, db, confirm);
}

// Signing and delivery commit independently. Poll only the local receipt.
// A missing receipt never authorises sending the document a second time.
export async function confirmAndObserve(cwd, a, db, confirm, publicKeyFile) {
  const task = a.subject.task;
  assert(
    db.prepare("SELECT 1 FROM signature_dispatch WHERE task=?").get(task),
    "Automatic dispatch was not enrolled",
  );
  const stored = db.prepare("SELECT 1 FROM delivery_receipt WHERE task=?");
  assert.equal(stored.get(task), undefined);
  await confirm();
  const deadline = performance.now() + 45000;
  while (!stored.get(task) && performance.now() < deadline) await delay(250);
  verifyDelivery(cwd, a, db, publicKeyFile);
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
  if (!row) {
    const pending = db
      .prepare("SELECT 1 FROM pending_delivery WHERE task=?")
      .get(task);
    const received = existsSync(join(cwd, inbox));
    // Report only state. The inbox itself contains private document proofs.
    assert.fail(
      "Missing delivery receipt; eligible=" +
        Boolean(pending) +
        ", receiver entry=" +
        received +
        ". Reconcile before retry.",
    );
  }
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

// Synthetic sale oracle. Never print document text or model inputs on failure.
export function verifyPassage(start, side, bytes) {
  const { evidence, input, route } = start;
  const { submission, publication, reader } = evidence;
  assert.ok(
    ["buyer", "seller"].includes(side) &&
      reader === side + "_conveyancer" &&
      route === side + "_intake",
    "wrong firm",
  );
  assert.ok(hash(bytes) === publication, "changed publication");
  const text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  const sections = text.split("\n%PMD:body\n");
  assert.equal(sections.length, 2);
  const parts = sections[1].split("%PMD:style\n");
  assert.equal(parts.length, 2);
  const body = parts[0];
  const [question, ...lines] = input.prompt.split("\n");
  assert.ok(question.trim());
  if (submission) {
    const receipt = submission.input;
    assert.ok(
      receipt.submitter === side &&
        receipt.case_id === "CASE-01" &&
        receipt.pmd_sha256 === publication &&
        submission.identity === side + "_service_receipt",
      "wrong private submission",
    );
    assert.ok(
      body.length > 0 && lines.join("\n") === body,
      "submission passage mismatch",
    );
  } else {
    const [title, blank, version, gap, ...rest] = body.split("\n");
    const terms = title === "# Memorandum of sale";
    const revision = terms ? 2 : 1;
    assert.ok(
      terms ||
        title ===
          (side === "buyer"
            ? "# Mortgage offer summary"
            : "# Fixtures and fittings"),
      "private document mismatch",
    );
    assert.ok(
      !blank &&
        !gap &&
        version === "18 Willow Avenue · CASE-01 · Revision " + revision,
      "stale revision",
    );
    const suffix = "\n\nSynthetic training matter.\n";
    const content = rest.join("\n");
    assert.ok(
      content.endsWith(suffix) &&
        content.length > suffix.length &&
        lines.shift() ===
          "Passage from " + title.slice(2) + ", revision " + revision + ":" &&
        lines.join("\n") === content.slice(0, -suffix.length),
      "document passage mismatch",
    );
  }
}

export function verifyExecutedPassage(project, start, side, record) {
  const { evidence } = start;
  assert.match(evidence.publication, /^[0-9a-f]{64}$/);
  const directory = evidence.submission ? "incoming" : "publications";
  const bytes = readFileSync(join(project, directory, evidence.publication));
  const input = { ...start.input };
  if (evidence.passage) {
    const { field, offset, length, sha256 } = evidence.passage;
    assert.equal(field, "prompt");
    assert.ok(
      Number.isSafeInteger(offset) &&
        offset >= 0 &&
        Number.isSafeInteger(length) &&
        length > 0 &&
        offset + length <= bytes.length,
    );
    const selection = bytes.subarray(offset, offset + length);
    assert.ok(hash(selection) === sha256, "changed excerpt");
    input.prompt += new TextDecoder("utf-8", { fatal: true }).decode(selection);
  }
  assert.ok(
    record.actor === side + "_service" &&
      record.route === start.route &&
      record.contract === start.contract &&
      record.input_json === JSON.stringify(input),
    "unexpected finding input",
  );
  verifyPassage({ ...start, input }, side, bytes);
}

// A receipt alone cannot rule out a second execution after a restart.
// This disposable sale uses one tenant and three assignments per firm.
export function verifySaleIntakes(journal, receipts) {
  const jobs = journal
    .prepare(
      `
    SELECT tenant, id, status, json_extract(record,'$.actor') actor,
           json_extract(record,'$.route') route
      FROM executions
     WHERE json_extract(record,'$.route') IN ('buyer_intake','seller_intake')
  `,
    )
    .all();
  assert.equal(jobs.length, 6);
  assert.equal(receipts.length, jobs.length);
  const remaining = new Map(receipts.map((r) => [r.execution, r.actor]));
  assert.equal(remaining.size, jobs.length);
  for (const side of ["buyer", "seller"]) {
    const assigned = jobs.filter((job) => job.route === side + "_intake");
    assert.equal(assigned.length, 3);
    for (const job of assigned) {
      assert.equal(job.tenant, "local");
      assert.equal(job.status, "Completed");
      assert.equal(job.actor, side + "_service");
      assert.equal(remaining.get(job.id), job.actor);
      remaining.delete(job.id);
    }
  }
  assert.equal(remaining.size, 0);
}
