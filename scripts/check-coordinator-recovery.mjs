import plans from "../sdk/tests/house-record-plan.cjs";
import { installEvents } from "../sdk/tests/record-events.mjs";
import { installReceipts, receiptId } from "../sdk/tests/record-receipts.mjs";
import { createHash } from "node:crypto";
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
  const filters = JSON.parse(read("coordinator/receipts.json"));
  const events = installEvents(
    scratch,
    JSON.parse(read("coordinator/records.json")).capabilities,
    filters,
    JSON.parse(read("coordinator/events.json")),
  );
  assert.equal(events.size, 6);
  const receipts = installReceipts(
    scratch,
    JSON.parse(read("coordinator/records.json")).capabilities,
    filters,
  );
  assert.equal(receipts.size, 14);
  const ledger = new Map(
    readFileSync("docs/evidence/pc07/legacy.tsv", "utf8")
      .trimEnd()
      .split("\n")
      .map((row) => row.split("\t")),
  );
  for (const [name, { id, sql }] of events) {
    assert.equal(readFileSync(join(scratch, id + ".sql"), "utf8"), sql);
    // Restore only historical table aliases and whitespace for the original digest.
    const original = sql
      .replace(
        /(settlement|payment_hold|completion_calendar) x WHERE [^)]+/g,
        (clause, table) => {
          const alias = {
            settlement: "s",
            payment_hold: "h",
            completion_calendar: "c",
          }[table];
          return clause.replace(/\bx\b/g, alias);
        },
      )
      .replace(
        " AND EXISTS(SELECT 1 FROM completion_calendar",
        "\n AND EXISTS(SELECT 1 FROM completion_calendar",
      );
    assert.equal(
      createHash("sha256").update(original).digest("hex"),
      ledger.get(
        "examples/house-buying/coordinator/statements/" + name + "_set.sql",
      ),
      name,
    );
  }
  for (const [id, sql] of receipts) {
    const name = id.startsWith("exact_")
      ? id.slice(6)
      : Object.keys(filters).find((key) => receiptId(key, filters[key]) === id);
    assert.ok(name);
    const path =
      "examples/house-buying/coordinator/statements/" + name + "_get.sql";
    assert.equal(
      createHash("sha256").update(sql).digest("hex"),
      ledger.get(path),
    );
    assert.equal(readFileSync(join(scratch, id + ".sql"), "utf8"), sql);
  }
  const receipt = (db, name, ...values) => {
    const query = db.prepare(receipts.get("exact_" + name));
    assert.deepEqual(Object.values(query.get(...values)), values);
    for (let i = 0; i < values.length; i++) {
      const changed = [...values];
      changed[i] += typeof changed[i] === "number" ? 1 : "!";
      assert.equal(query.get(...changed), undefined);
    }
  };
  const fixed = (db, name, ...args) =>
    db.prepare(receipts.get(receiptId(name, filters[name]))).get(...args);
  const source = join(scratch, "coordinator.sqlite");
  const recovery = join(scratch, "coordinator-recovery.sqlite");
  const sale = "sale";
  const first = "a".repeat(64);
  const second = "b".repeat(64);
  const evidence = "c".repeat(64);
  const prepareRecord = (db, name) =>
    db.prepare(plans.lookup("examples/house-buying/coordinator","statements/"+name));
  const blockers = (db) => prepareRecord(db, "case_blockers_get").get(sale);
  const original = new DatabaseSync(source);
  try {
    original.exec(plans.lookup("examples/house-buying/coordinator","schema"));
    prepareRecord(original, "create_case_set").run(
      sale,
      "Title",
      "Street",
      62500000,
    );
    prepareRecord(original, "instruct_buyer_set").run(
      sale,
      "sarah",
      first,
      evidence,
      10,
      18,
    );
    prepareRecord(original, "instruct_seller_set").run(
      sale,
      "james",
      second,
      evidence,
      15,
      20,
    );
    assert.equal(blockers(original).missing_instructions, 0);
    const buyer = [sale, "sarah", first, evidence, 10, 18],
      seller = [sale, "james", second, evidence, 15, 20];
    assert.equal(fixed(original, "instruct_buyer", ...buyer).actor, "sarah");
    assert.equal(fixed(original, "instruct_seller", ...seller).actor, "james");
    assert.equal(fixed(original, "instruct_seller", ...buyer), undefined);
    assert.equal(fixed(original, "instruct_buyer", ...seller), undefined);
    receipt(original, "create_case", sale, "Title", "Street", 62500000);
    const amounts = [50000000, 12700000, 6250000, 200000, 20000000, 42500000];
    assert.equal(
      prepareRecord(original, "reconcile_set").run(sale, 1, ...amounts).changes,
      1,
    );
    receipt(original, "reconcile", sale, 1, ...amounts);
    const date = prepareRecord(original, "set_date_set");
    for (const day of [12, 19]) assert.equal(date.run(sale, 1, day).changes, 0);
    assert.equal(date.run(sale, 1, 16).changes, 1);
    const alert = prepareRecord(original, "report_fraud_set");
    for (const id of [first, second])
      assert.equal(alert.run(sale, 1, id).changes, 1);
    assert.equal(alert.run(sale, 1, second).changes, 0);
    assert.equal(blockers(original).unresolved_alerts, 2);
    receipt(original, "set_date", sale, 1, 16);
    receipt(original, "report_fraud", sale, 1, first);
    await backup(original, recovery);
  } finally {
    original.close();
  }
  const prior = readFileSync(source);
  const restored = new DatabaseSync(recovery);
  try {
    const verify = prepareRecord(restored, "verify_payee_set");
    assert.equal(verify.run(sale, 2, first, evidence).changes, 0);
    assert.equal(verify.run("other", 1, first, evidence).changes, 0);
    restored.exec("BEGIN");
    assert.equal(verify.run(sale, 1, first, evidence).changes, 1);
    assert.equal(blockers(restored).unresolved_alerts, 1);
    receipt(restored, "verify_payee", sale, 1, first, evidence);
    restored.exec("ROLLBACK");
    assert.equal(
      restored
        .prepare(receipts.get("exact_verify_payee"))
        .get(sale, 1, first, evidence),
      undefined,
    );
    assert.equal(blockers(restored).unresolved_alerts, 2);
    assert.equal(verify.run(sale, 1, first, evidence).changes, 1);
    assert.equal(verify.run(sale, 1, first, second).changes, 0);
    assert.equal(
      restored.prepare(events.get("withdraw").sql).run(sale, 1, evidence)
        .changes,
      1,
    );
  } finally {
    restored.close();
  }
  const reopened = new DatabaseSync(recovery);
  try {
    assert.equal(
      prepareRecord(reopened, "case_status_get").get(sale).stage,
      "withdrawn",
    );
    receipt(reopened, "verify_payee", sale, 1, first, evidence);
    receipt(reopened, "set_date", sale, 1, 16);
    assert.equal(blockers(reopened).stopped, 1);
    assert.equal(
      fixed(reopened, "withdraw", sale, 1, evidence).event,
      "withdrawn",
    );
    for (const name of [
      "register",
      "release_keys",
      "complete",
      "exchange",
      "escalate",
      "confirm_funds",
    ])
      assert.equal(fixed(reopened, name, sale, 1, evidence), undefined);
    assert.equal(
      prepareRecord(reopened, "verify_payee_set").run(sale, 1, second, evidence)
        .changes,
      0,
    );
    assert.equal(
      reopened.prepare(events.get("withdraw").sql).run(sale, 1, second).changes,
      0,
    );
    assert.equal(blockers(reopened).unresolved_alerts, 1);
    assert.equal(
      reopened.prepare("SELECT due_day FROM completion_calendar").get().due_day,
      16,
    );
    assert.throws(
      () => prepareRecord(reopened, "receive_proposal").run(sale, 2, 61500000),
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
