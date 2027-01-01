import plans from "../sdk/tests/house-record-plan.cjs";
import { installTransitions } from "../sdk/tests/record-transitions.mjs";
// Synthetic seller records only. Preserve every historical receipt on replay.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { backup, DatabaseSync } from "node:sqlite";
import { installReceipts, receiptId } from "../sdk/tests/record-receipts.mjs";

const root = "examples/house-buying/sellerfirm/";
const read = (p) => readFileSync(root + p, "utf8");
const { capabilities } = JSON.parse(read("records.json"));
const filters = JSON.parse(read("receipts.json"));
const history = new Map(
  readFileSync("docs/evidence/pc07/legacy.tsv", "utf8")
    .trimEnd()
    .split("\n")
    .map((line) => line.split("\t")),
);
const scratch = mkdtempSync(join(tmpdir(), "seller-recovery-"));
const db = new DatabaseSync(":memory:");
try {
  const changes = installTransitions(
    scratch,
    capabilities,
    filters,
    JSON.parse(read("transitions.json")),
  );
  assert.equal(changes.size, 4);
  for (const [name, { id, sql }] of changes) {
    assert.equal(readFileSync(join(scratch, id + ".sql"), "utf8"), sql);
    assert.equal(
      createHash("sha256").update(sql).digest("hex"),
      history.get(root + "statements/" + name + "_write.sql"),
    );
  }
  const statements = installReceipts(scratch, capabilities, filters);
  assert.equal(statements.size, 9);
  const get = (name, db, ...args) =>
    db.prepare(statements.get(receiptId(name, filters[name]))).get(...args);
  db.exec(plans.lookup(root,"schema"));
  for (const name of ["upload", ...Object.keys(filters)]) {
    const id = receiptId(name, filters[name]);
    const source = readFileSync(join(scratch, id + ".sql"), "utf8");
    const prior =
      {
        raise_enquiry: "raise_get",
        draft_source: "draft_source",
        search_source: "search_source",
        document_version: "document_version_projection",
      }[name] ?? name + "_receipt";
    // The original question read used a newline before WHERE.
    const original =
      name === "raise_enquiry" ? source.replace(" WHERE ", "\nWHERE ") : source;
    assert.equal(
      createHash("sha256").update(original).digest("hex"),
      history.get(root + "statements/" + prior + ".sql"),
    );
    db.prepare(source);
  }
  const sale = "FG-CONV-001",
    subject = "certificate",
    digest = "b".repeat(64);
  const write = (name, ...args) =>
    db.prepare(plans.lookup(root,"statements/"+name)).run(...args).changes;
  for (const name of ["search_source", "draft_source"]) {
    assert.equal(
      get(name, db, sale).document,
      filters[name].constants.document,
    );
    assert.equal(get(name, db, "other"), undefined);
  }
  const question = [sale, subject, "Question", "task", 100];
  assert.equal(write("raise_set", ...question), 1);
  assert.equal(get("raise_enquiry", db, ...question).revision, 1);
  const upload = [sale, digest, subject, 1];
  assert.equal(write("upload_write", ...upload), 1);
  assert.equal(get("upload", db, ...upload).digest, digest);
  assert.equal(get("document_version", db, sale, subject, 1).digest, digest);
  assert.equal(get("document_version", db, sale, subject, 2), undefined);
  const expected = [];
  for (const [index, action] of [
    "respond",
    "authorise",
    "reopen",
    "respond",
    "authorise",
    "accept",
  ].entries()) {
    const args = [sale, subject, index + 1, digest, "decision " + index];
    const update = db.prepare(changes.get(action).sql);
    const apply = () => update.run(...args).changes;
    for (const [field, value] of [
      [0, "other"],
      [1, "different"],
      [2, index],
      [3, "a".repeat(64)],
      [4, " "],
      [4, "x".repeat(513)],
    ]) {
      assert.equal(update.run(...args.with(field, value)).changes, 0);
    }
    assert.equal(get(action, db, ...args), undefined);
    db.exec("BEGIN");
    assert.equal(apply(), 1);
    db.exec("ROLLBACK");
    assert.equal(get(action, db, ...args), undefined);
    assert.equal(apply(), 1);
    assert.equal(apply(), 0);
    const row = get(action, db, ...args);
    assert.equal(row.revision, index + 2);
    assert.equal(row.status, filters[action].constants.status);
    assert.equal(get(action, db, "other", ...args.slice(1)), undefined);
    assert.equal(get(action, db, ...args.slice(0, -1), "altered"), undefined);
    expected.push({ action, args, row });
  }
  const path = join(scratch, "copy.sqlite");
  await backup(db, path);
  const restored = new DatabaseSync(path, { readOnly: true });
  try {
    for (const { action, args, row } of expected)
      assert.deepEqual(get(action, restored, ...args), row);
    assert.equal(
      restored.prepare("SELECT count(*) n FROM enquiry_history").get().n,
      6,
    );
  } finally {
    restored.close();
  }
  console.log(
    "Nine generated seller reads and six restored enquiry revisions verified",
  );
} finally {
  db.close();
  rmSync(scratch, { recursive: true, force: true });
}
