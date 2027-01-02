import plans from "../../../sdk/tests/house-record-plan.cjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const read = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
const db = new DatabaseSync(":memory:");
try {
  db.exec("PRAGMA foreign_keys=ON");
  for (const name of [
    "../coordinator/schema",
    "./membership",
    "./documents",
    "./document-assets",
    "./document-reviews",
  ]) {
    db.exec(read(name));
  }
  db.exec(
    "INSERT INTO sale VALUES ('case-1','record','18 Willow Avenue',62500000)",
  );
  db.exec(
    "INSERT INTO matter_assignment(tenant,actor,case_id) VALUES ('local','reviewer','case-1'),('local','other','case-1')",
  );
  const publication = db.prepare(
    "INSERT INTO matter_document(case_id,document_id,revision,title,pmd_sha256,body) VALUES ('case-1','contract',?,'Contract',?,'sample')",
  );
  const grant = db.prepare(
    "INSERT INTO matter_document_grant VALUES ('local','reviewer','case-1','contract',?)",
  );
  const task = db.prepare(
    "INSERT INTO matter_document_review(tenant,actor,case_id,document_id,revision) VALUES ('local','reviewer','case-1','contract',?)",
  );
  const open = db.prepare(read("./statements/document_review_open"));
  const record = db.prepare(read("./statements/document_review_record"));
  const receipt = db.prepare(read("./statements/document_review_receipt"));
  const first = ["local", "reviewer", "case-1", "contract", 1];
  const second = ["local", "reviewer", "case-1", "contract", 2];
  publication.run(1, "a".repeat(64));
  grant.run(1);
  task.run(1);
  assert.equal(open.get(...first).pmd_sha256, "a".repeat(64));
  assert.equal(open.get("local", "other", "case-1", "contract", 1), undefined);
  assert.equal(record.run(...first, "b".repeat(64)).changes, 0);
  publication.run(2, "b".repeat(64));
  assert.equal(record.run(...first, "a".repeat(64)).changes, 0);
  assert.equal(receipt.get(...first, "a".repeat(64)), undefined);
  grant.run(2);
  task.run(2);
  assert.equal(record.run(...second, "b".repeat(64)).changes, 1);
  assert.equal(
    receipt.get(...second, "b".repeat(64)).decision,
    "Review recorded",
  );
  assert.equal(open.get(...second), undefined);
  db.exec("DELETE FROM matter_document_grant WHERE revision=2");
  assert.equal(receipt.get(...second, "b".repeat(64)), undefined);
  console.log(
    "Document-review ownership, digest binding, supersession and revocation passed.",
  );
} finally {
  db.close();
}
