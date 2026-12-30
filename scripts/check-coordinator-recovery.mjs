import assert from "node:assert/strict";
import { mkdtempSync, rmSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { backup, DatabaseSync } from "node:sqlite";

const read = (file) =>
  readFileSync(join("examples/house-buying", file), "utf8");
const scratch = mkdtempSync(join(tmpdir(), "coordinator-recovery-"));
try {
  await checkCoordinatorRecovery();
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

// Exercise historical coordinator statements against a fresh synthetic case.
// The recovered copy must keep each independent hold and the agreed date.
async function checkCoordinatorRecovery() {
  const source = join(scratch, "coordinator.sqlite");
  const recovery = join(scratch, "coordinator-recovery.sqlite");
  const sale = "sale";
  const first = "a".repeat(64);
  const second = "b".repeat(64);
  const evidence = "c".repeat(64);
  const statement = (db, name) =>
    db.prepare(read("coordinator/statements/" + name + ".sql"));
  const blockers = (db) => statement(db, "case_blockers_get").get(sale);
  const original = new DatabaseSync(source);
  try {
    original.exec(read("coordinator/schema.sql"));
    statement(original, "create_case_set").run(
      sale,
      "Title",
      "Street",
      62500000,
    );
    statement(original, "instruct_buyer_set").run(
      sale,
      "sarah",
      first,
      evidence,
      10,
      18,
    );
    statement(original, "instruct_seller_set").run(
      sale,
      "james",
      second,
      evidence,
      15,
      20,
    );
    assert.equal(blockers(original).missing_instructions, 0);
    const date = statement(original, "set_date_set");
    for (const day of [12, 19]) assert.equal(date.run(sale, 1, day).changes, 0);
    assert.equal(date.run(sale, 1, 16).changes, 1);
    const alert = statement(original, "report_fraud_set");
    for (const id of [first, second])
      assert.equal(alert.run(sale, 1, id).changes, 1);
    assert.equal(alert.run(sale, 1, second).changes, 0);
    assert.equal(blockers(original).unresolved_alerts, 2);
    await backup(original, recovery);
  } finally {
    original.close();
  }
  const prior = readFileSync(source);
  const restored = new DatabaseSync(recovery);
  try {
    const verify = statement(restored, "verify_payee_set");
    assert.equal(verify.run(sale, 2, first, evidence).changes, 0);
    assert.equal(verify.run("other", 1, first, evidence).changes, 0);
    restored.exec("BEGIN");
    assert.equal(verify.run(sale, 1, first, evidence).changes, 1);
    assert.equal(blockers(restored).unresolved_alerts, 1);
    restored.exec("ROLLBACK");
    assert.equal(blockers(restored).unresolved_alerts, 2);
    assert.equal(verify.run(sale, 1, first, evidence).changes, 1);
    assert.equal(verify.run(sale, 1, first, second).changes, 0);
    assert.equal(
      statement(restored, "withdraw_set").run(sale, 1, evidence).changes,
      1,
    );
  } finally {
    restored.close();
  }
  const reopened = new DatabaseSync(recovery);
  try {
    assert.equal(
      statement(reopened, "case_status_get").get(sale).stage,
      "withdrawn",
    );
    assert.equal(blockers(reopened).stopped, 1);
    assert.equal(
      statement(reopened, "verify_payee_set").run(sale, 1, second, evidence)
        .changes,
      0,
    );
    assert.equal(
      statement(reopened, "withdraw_set").run(sale, 1, second).changes,
      0,
    );
    assert.equal(blockers(reopened).unresolved_alerts, 1);
    assert.equal(
      reopened.prepare("SELECT due_day FROM completion_calendar").get().due_day,
      16,
    );
    assert.throws(
      () => statement(reopened, "receive_proposal").run(sale, 2, 61500000),
      /offer locked/,
    );
    assert.equal(blockers(reopened).pending_offer, 0);
    assert.deepEqual(readFileSync(source), prior);
  } finally {
    reopened.close();
  }
  console.log(
    "Coordinator date, two holds, rollback and withdrawal recovery passed.",
  );
}
