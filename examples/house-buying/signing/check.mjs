import plans from "../../../sdk/tests/house-record-plan.cjs";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const read = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
const db = new DatabaseSync(":memory:");
db.exec("PRAGMA foreign_keys=ON");
for (const file of [
  "../coordinator/schema",
  "../portfolio/membership",
  "assignments",
])
  db.exec(read(file));
const app = JSON.parse(read("application.json")),
  queries = {};
for (const cap of Object.values(app.capabilities)) {
  for (const { id, columns } of cap.config.statements ?? []) {
    const stmt = db.prepare(read("statements/" + id));
    assert.deepEqual(
      stmt.columns().map((c) => c.name),
      columns,
    );
    queries[[...plans.load(new URL("./", import.meta.url)).operations].find(([,op])=>op.id===id)[0]] = stmt;
  }
}
const {
  signature_tasks: tasks,
  signature_check: open,
  signature_record: record,
  signature_result: result,
} = queries;
db.exec(`INSERT INTO sale VALUES('sale','Test','Address',100);
INSERT INTO matter_assignment(tenant,actor,case_id) VALUES ('org','a','sale'),('org','b','sale');`);
const editor = JSON.parse(read("../buyerlegal/documents/editor.json"));
db.prepare(
  "INSERT INTO signature_assignment VALUES('doc','org','sale',1,'a','b','Review','docx',?,?,?,0)",
).run(editor.original, editor.reviewed, Date.now() + 300000);
const a = ["org", "a", "sale"],
  b = ["org", "b", "sale"];
const entry = JSON.parse(tasks.get(...a).sign_task);
assert.equal(tasks.get(...b).counter_task, "");
const args = (who, peer) => [...who, "doc", entry.subject, peer];
const first = args(a, 0),
  second = args(b, 1);
const access = queries.revision_open,
  upload = queries.revision_record;
assert.equal(open.get(...first).eligible, 0);
assert.equal(access.get(...b, "doc"), undefined);
assert.equal(access.get(...a, "doc").received, 0);
assert.equal(tasks.get(...a).imported, 0);
assert.equal(upload.run(...a, "doc", editor.original, 10).changes, 0);
assert.equal(upload.run(...b, "doc", editor.reviewed, 10).changes, 0);
assert.equal(upload.run(...a, "doc", editor.reviewed, 10).changes, 1);
assert.equal(upload.run(...a, "doc", editor.reviewed, 10).changes, 0);
assert.equal(
  queries.revision_receipt.get(...a, "doc", editor.reviewed, 10).digest,
  editor.reviewed,
);
assert.equal(access.get(...a, "doc").received, 1);
assert.equal(tasks.get(...a).imported, 1);
assert.equal(open.get(...first).eligible, 1);
for (const params of [
  second,
  args(a, 1),
  args(b, 0),
  first.with(0, "other"),
  first.with(4, "{}"),
  first.with(2, "wrong"),
])
  assert.equal(open.get(...params).eligible, 0);
// The database persists only nested provider replies. These SQL fixtures test ordering, not signatures.
const commit = (params, prior, digit) =>
  record.run(...params, prior, '{"test":' + digit + "}", digit.repeat(64))
    .changes;
for (const mutation of [
  "UPDATE signature_assignment SET revoked=1",
  "DELETE FROM matter_assignment WHERE actor='b'",
  "INSERT INTO offer(case_id,revision,price_pence,status) VALUES('sale',2,110,'proposed')",
  "INSERT INTO payment_hold VALUES('sale',1,'alert',NULL)",
]) {
  db.exec("SAVEPOINT before_change");
  db.exec(mutation);
  assert.equal(access.get(...a, "doc"), undefined);
  assert.equal(commit(first, "", "1"), 0);
  db.exec("ROLLBACK TO before_change; RELEASE before_change");
}
db.exec("INSERT INTO signature_dispatch VALUES('doc')");
assert.equal(commit(first, "", "1"), 1);
assert.equal(access.get(...a, "doc"), undefined);
assert.equal(access.get(...b, "doc").can_upload, 0);
assert.equal(result.get(0, "doc").recorded, 1);
assert.equal(result.get(0, "doc").dispatch, 0);
assert.equal(commit(first, "", "1"), 0);
assert.equal(tasks.get(...a).sign_task, "");
assert.equal(JSON.parse(tasks.get(...b).counter_task).subject, entry.subject);
assert.equal(commit(second, "", "2"), 0);
assert.equal(result.get(1, "doc").dispatch, 0);
assert.equal(commit(second, open.get(...second).prior, "2"), 1);
assert.equal(result.get(1, "doc").dispatch, 1);
assert.equal(result.get(1, "doc").decision, "Countersignature recorded");
assert.equal(tasks.get(...b).counter_task, "");
assert.equal(
  db.prepare("SELECT count(*) AS n FROM signature_receipt").get().n,
  2,
);
// Same sale, same revision and signers. Neither format can satisfy the other.
const pmd = (version) =>
  createHash("sha256")
    .update(
      readFileSync(new URL("documents/" + version + ".pmd", import.meta.url)),
    )
    .digest("hex");
db.prepare(
  "INSERT INTO signature_assignment VALUES('print','org','sale',1,'a','b','Review','pmd',?,?,?,0)",
).run(pmd("original"), pmd("reviewed"), Date.now() + 300000);
assert.equal(upload.run(...a, "print", editor.reviewed, 10).changes, 0);
assert.equal(upload.run(...a, "print", pmd("reviewed"), 10).changes, 1);
const printTask = JSON.parse(tasks.get(...a).sign_task);
assert.equal(JSON.parse(printTask.subject).format, "pmd");
const author = [...a, "print", printTask.subject, 0],
  peer = [...b, "print", printTask.subject, 1];
assert.equal(commit(author.with(4, entry.subject), "", "3"), 0);
assert.equal(commit(author, "", "3"), 1);
const docxProof = db
  .prepare("SELECT proof FROM signature_receipt WHERE task='doc' AND actor='a'")
  .get().proof;
assert.equal(commit(peer, docxProof, "4"), 0);
const pmdProof = open.get(...peer).prior;
db.exec(
  "SAVEPOINT revoke; UPDATE signature_assignment SET revoked=1 WHERE task='print'",
);
assert.equal(commit(peer, pmdProof, "4"), 0);
db.exec("ROLLBACK TO revoke; RELEASE revoke");
assert.equal(commit(peer, pmdProof, "4"), 1);
assert.equal(result.get(1, "print").dispatch, 0);
assert.equal(commit(peer, pmdProof, "5"), 0);
assert.equal(db.prepare("SELECT count(*) AS n FROM signature_due").get().n, 0);
// Delivery is a separate transaction. No external effects or real signatures in this SQL test.
db.exec(read("delivery/schema"));
const pair = db.prepare(read("delivery/statements/delivery_pair"));
const save = db.prepare(read("delivery/statements/delivery_record"));
const scope = [...b, "doc"];
assert.equal(pair.get(...a, "doc"), undefined);
assert.equal(pair.get(...b, "unknown"), undefined);
assert.equal(pair.get(...scope.with(0, "different")), undefined);
const message = pair.get(...scope);
const argsForDelivery = [
  ...scope,
  message.approval,
  message.countersignature,
  "{}",
  "6".repeat(64),
];
assert.equal(save.run(...argsForDelivery.with(4, "wrong")).changes, 0);
for (const update of [
  "UPDATE signature_assignment SET revoked=1",
  "DELETE FROM matter_assignment WHERE actor='a'",
  "INSERT INTO payment_hold VALUES('sale',1,'alert',NULL)",
  "INSERT INTO offer(case_id,revision,price_pence,status) VALUES('sale',2,110,'proposed')",
]) {
  db.exec("SAVEPOINT stale");
  db.exec(update);
  assert.equal(pair.get(...scope), undefined);
  assert.equal(save.run(...argsForDelivery).changes, 0);
  db.exec("ROLLBACK TO stale; RELEASE stale");
}
assert.equal(save.run(...argsForDelivery).changes, 1);
assert.equal(pair.get(...scope), undefined);
assert.equal(save.run(...argsForDelivery).changes, 0);
assert.equal(pair.get(...b, "print").approval, pmdProof);
db.close();
console.log(
  "Two-party signing order, case isolation, replay, revocation, hold and stale task checks passed",
);
