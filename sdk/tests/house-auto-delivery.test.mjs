import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import {
  confirmAndObserve,
  verifyDelivery,
  verifyPassage,
  verifySaleIntakes,
} from "./house-auto-delivery.mjs";

function setup(t) {
  const dir = mkdtempSync(join(tmpdir(), "delivery-observer-"));
  const db = new DatabaseSync(":memory:");
  t.after(() => {
    db.close();
    rmSync(dir, { recursive: true });
  });
  db.exec(`CREATE TABLE signature_dispatch(task TEXT PRIMARY KEY);
    CREATE TABLE pending_delivery(task TEXT PRIMARY KEY);
    CREATE TABLE delivery_receipt(task TEXT PRIMARY KEY, acknowledgment TEXT, digest TEXT);`);
  const a = {
    subject: { task: "private-task" },
    recipient: "private-recipient",
  };
  return { dir, db, a };
}

test("missing enrolment or existing receipt prevents another confirmation", async (t) => {
  const { dir, db, a } = setup(t);
  let calls = 0;
  const attempt = () =>
    confirmAndObserve(dir, a, db, async () => {
      calls++;
    });
  await assert.rejects(attempt(), /not enrolled/);
  db.exec(
    "INSERT INTO signature_dispatch VALUES('private-task'); INSERT INTO delivery_receipt VALUES('private-task','ack','digest')",
  );
  await assert.rejects(attempt(), assert.AssertionError);
  assert.equal(calls, 0);
});

test("unknown receipt outcome reports only eligibility and receiver presence", (t) => {
  const { dir, db, a } = setup(t);
  const inspect = (pending, received) =>
    assert.throws(
      () => verifyDelivery(dir, a, db),
      (error) =>
        error.message ===
        `Missing delivery receipt; eligible=${pending}, receiver entry=${received}. Reconcile before retry.`,
    );
  inspect(false, false);
  db.exec("INSERT INTO pending_delivery VALUES('private-task')");
  inspect(true, false);
  mkdirSync(join(dir, "inbox"));
  const key = createHash("sha256")
    .update(JSON.stringify([a.recipient, a.subject.task]))
    .digest("hex");
  writeFileSync(join(dir, "inbox", key), "private proof");
  inspect(true, true);
  assert.equal(
    db.prepare("SELECT count(*) n FROM delivery_receipt").get().n,
    0,
  );
});

test("finding binds the full passage to the right case, version and firm", () => {
  const passage = "Private £100 allowance.\n\nExcluded costs.";
  const title = "Mortgage offer summary";
  const bytes = Buffer.from(
    "%PMD-0.1\n%PMD:body\n# " +
      title +
      "\n\n18 Willow Avenue · CASE-01 · Revision 1\n\n" +
      passage +
      "\n\nSynthetic training matter.\n%PMD:style\n",
  );
  const start = {
    route: "buyer_intake",
    evidence: {
      reader: "buyer_conveyancer",
      publication: createHash("sha256").update(bytes).digest("hex"),
    },
    input: {
      prompt: "Allowance?\nPassage from " + title + ", revision 1:\n" + passage,
    },
  };
  verifyPassage(start, "buyer", bytes);
  assert.throws(() => verifyPassage(start, "seller", bytes), /wrong firm/);
  assert.throws(
    () => verifyPassage(start, "buyer", bytes.subarray(1)),
    /changed publication/,
  );
  for (const prompt of [
    start.input.prompt.replace("100", "500"),
    start.input.prompt.replace("revision 1", "revision 2"),
    start.input.prompt.split("\n\n")[0],
  ]) {
    assert.throws(
      () => verifyPassage({ ...start, input: { prompt } }, "buyer", bytes),
      /passage mismatch/,
    );
  }
});
test("incoming evidence belongs to the submitting side and exact receipt", () => {
  const body = "# Statement\n\nI confirm.\n";
  const bytes = Buffer.from("%PMD-0.1\n%PMD:body\n" + body + "%PMD:style\n");
  const publication = createHash("sha256").update(bytes).digest("hex");
  const input = {
    case_id: "CASE-01",
    submitter: "seller",
    pmd_sha256: publication,
  };
  const submission = { identity: "seller_service_receipt", input };
  const start = {
    route: "seller_intake",
    evidence: { reader: "seller_conveyancer", publication, submission },
    input: { prompt: "Confirmed?\n" + body },
  };
  verifyPassage(start, "seller", bytes);
  for (const change of [
    { submitter: "buyer" },
    { case_id: "CASE-02" },
    { pmd_sha256: "0".repeat(64) },
  ]) {
    submission.input = { ...input, ...change };
    assert.throws(
      () => verifyPassage(start, "seller", bytes),
      /wrong private submission/,
    );
  }
});

test("sale restart requires every firm intake to have one matching receipt", (t) => {
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  db.exec(
    "CREATE TABLE executions(tenant TEXT, id TEXT, status TEXT, record TEXT)",
  );
  const receipts = [];
  for (const side of ["buyer", "seller"]) {
    const actor = side + "_service";
    for (let i = 0; i < 3; i++) {
      const execution = side + i;
      receipts.push({ actor, execution });
      db.prepare("INSERT INTO executions VALUES ('local',?,'Completed',?)").run(
        execution,
        JSON.stringify({ actor, route: side + "_intake" }),
      );
    }
  }
  verifySaleIntakes(db, [...receipts].reverse());
  assert.throws(() =>
    verifySaleIntakes(db, [...receipts.slice(1), receipts[1]]),
  );
  for (const change of [
    "UPDATE executions SET tenant='other'",
    "UPDATE executions SET status='Failed'",
    "UPDATE executions SET record=json_set(record,'$.actor','seller_service')",
    "INSERT INTO executions SELECT tenant,'extra',status,record FROM executions LIMIT 1",
  ]) {
    db.exec("BEGIN");
    db.exec(change);
    assert.throws(() => verifySaleIntakes(db, receipts));
    db.exec("ROLLBACK");
  }
});

test("enrolled countersigning cannot complete without a verified durable receipt", () => {
  const app = JSON.parse(
    readFileSync(
      new URL(
        "../../examples/house-buying/signing/application.json",
        import.meta.url,
      ),
    ),
  );
  const steps = app.capabilities.countersign_revision.config.steps;
  const required = (branch, field) => {
    assert.equal(branch.op, "branch");
    assert.equal(branch.field, field);
    assert.equal(branch.equals, true);
    assert.deepEqual(branch.no, [{ op: "reject" }]);
    return branch.yes;
  };
  const [dispatch] = required(steps.at(-1), "recorded");
  assert.equal(dispatch.field, "dispatch");
  assert.equal(dispatch.equals, true);
  assert.deepEqual(dispatch.no, []); // Explicit offline outbox mode.
  const [pair, send, confirmed] = dispatch.yes;
  assert.equal(pair.target, "delivery_pair");
  assert.equal(send.target, "send_pair");
  const [persist, delivered] = required(confirmed, send.output.confirmed);
  assert.equal(persist.target, "delivery_record");
  assert.equal(persist.input.acknowledgment, send.output.acknowledgment);
  assert.equal(persist.input.digest, send.output.digest);
  assert.deepEqual(required(delivered, persist.output.recorded), []);
});
