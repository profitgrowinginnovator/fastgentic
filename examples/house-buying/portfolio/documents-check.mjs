import plans from "../../../sdk/tests/house-record-plan.cjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const source = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
const db = new DatabaseSync(":memory:");
try {
  db.exec("PRAGMA foreign_keys=ON");
  db.exec(source("../coordinator/schema"));
  db.exec(source("./membership"));
  db.exec(source("./documents"));
  db.exec(source("./documents"));
  db.exec(source("./document-assets"));
  db.exec(source("./document-reviews"));
  db.exec(source("./document-submissions"));
  db.exec(source("./document-publications"));
  db.exec(source("./document-approvals"));
  db.prepare("INSERT INTO sale VALUES (?, ?, ?, ?)").run(
    "case-1",
    "Sample title",
    "18 Willow Avenue",
    62500000,
  );
  const assign = db.prepare(
    "INSERT INTO matter_assignment(tenant, actor, case_id) VALUES (?, ?, 'case-1')",
  );
  assign.run("local", "reviewer");
  assign.run("local", "other");
  assign.run("outside", "reviewer");
  const publish = db.prepare(
    "INSERT INTO matter_document(case_id, document_id, revision, title, pmd_sha256, body) VALUES ('case-1', 'contract', ?, 'Draft contract', ?, ?)",
  );
  const share = db.prepare(
    "INSERT INTO matter_document_grant VALUES ('local', 'reviewer', 'case-1', 'contract', ?)",
  );
  for (let revision = 1; revision <= 9; revision++) {
    publish.run(revision, "a".repeat(64), "Revision " + revision);
    share.run(revision);
  }
  const asset = db.prepare(
    "INSERT INTO matter_document_asset VALUES ('case-1','contract',?,?,?,?,?)",
  );
  asset.run(1, "page", 1, "b".repeat(64), 40);
  asset.run(1, "pmd", 0, "a".repeat(64), 120);
  asset.run(2, "pmd", 0, "b".repeat(64), 120);
  const lookup = db.prepare(source("./statements/matter_document_asset"));
  const page = lookup.get(
    "local",
    "reviewer",
    "case-1",
    "contract",
    1,
    "page",
    1,
  );
  assert.equal(page.media_type, "image/svg+xml");
  assert.equal(page.digest, "b".repeat(64));
  assert.equal(
    lookup.get("local", "other", "case-1", "contract", 1, "page", 1),
    undefined,
  );
  assert.equal(
    lookup.get("outside", "reviewer", "case-1", "contract", 1, "pmd", 0),
    undefined,
  );
  assert.equal(
    lookup.get("local", "reviewer", "case-1", "contract", 2, "pmd", 0),
    undefined,
  );
  assert.throws(
    () => asset.run(1, "page", 1, "c".repeat(64), 50),
    /already exists/,
  );
  const browse = db.prepare(source("./statements/matter_documents"));
  const read = db.prepare(source("./statements/matter_document"));
  const first = browse.get("local", "reviewer", "case-1", 0);
  const last = browse.get("local", "reviewer", "case-1", first.next);
  assert.deepEqual(
    JSON.parse(first.documents).map(({ revision }) => revision),
    [1, 2, 3, 4, 5, 6, 7, 8],
  );
  assert.deepEqual(
    JSON.parse(last.documents).map(({ revision }) => revision),
    [9],
  );
  assert.equal(last.next, 0);
  const revision = read.get("local", "reviewer", "case-1", "contract", 1);
  assert.equal(revision.page_count, 1);
  assert.equal(Object.hasOwn(revision, "body"), false);
  for (const [tenant, actor] of [
    ["outside", "reviewer"],
    ["local", "other"],
  ]) {
    assert.deepEqual(
      JSON.parse(browse.get(tenant, actor, "case-1", 0).documents),
      [],
    );
    assert.equal(read.get(tenant, actor, "case-1", "contract", 1), undefined);
  }
  assert.throws(
    () => publish.run(1, "b".repeat(64), "Replacement"),
    /already exists/,
  );
  assert.throws(
    () => db.exec("UPDATE matter_document SET body = 'Replacement'"),
    /new document revision/,
  );
  db.exec("DELETE FROM matter_document_grant WHERE revision=1");
  assert.equal(
    lookup.get("local", "reviewer", "case-1", "contract", 1, "page", 1),
    undefined,
  );
  assert.equal(
    read.get("local", "reviewer", "case-1", "contract", 1),
    undefined,
  );
  assert.equal(
    read.get("local", "reviewer", "case-1", "contract", 2).page_count,
    0,
  );
  db.exec(
    "DELETE FROM matter_assignment WHERE tenant='local' AND actor='reviewer'",
  );
  assert.equal(
    read.get("local", "reviewer", "case-1", "contract", 2),
    undefined,
  );
  console.log(
    "Document paging, immutable revisions, tenant and actor isolation, and grant revocation passed.",
  );
} finally {
  db.close();
}
