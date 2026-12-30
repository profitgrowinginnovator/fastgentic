import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { confirmAndObserve, verifyDelivery } from "./house-auto-delivery.mjs";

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
