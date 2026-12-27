import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const source = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const current = process.argv.includes("--current-detail");
const db = new DatabaseSync(":memory:");
try {
  db.exec("PRAGMA foreign_keys=ON");
  for (const path of [
    "../coordinator/schema.sql",
    "./membership.sql",
    "./workspace-entry.sql",
    "./documents.sql",
    "./document-assets.sql",
    "./document-reviews.sql",
    "./document-submissions.sql",
    "./document-publications.sql",
    "./document-approvals.sql",
    ...(current ? ["./settlement-tasks.sql", "./offer-decisions.sql"] : []),
  ]) db.exec(source(path));

  db.exec(`
    INSERT INTO sale VALUES ('case','Title','Address',100);
    INSERT INTO matter_assignment (tenant,actor,case_id)
    VALUES ('local','publisher','case'), ('local','sender','case'), ('local','approver','case'), ('other','publisher','case');
    INSERT INTO matter_document_request VALUES ('local','sender','case','request',1);
    INSERT INTO matter_publication_authority VALUES ('local','publisher','case');
  `);
  const digest = "a".repeat(64);
  db.prepare("INSERT INTO matter_document_submission VALUES ('local','sender','case','request',?,1000)").run(digest);

  const openPublication = db.prepare(source("./statements/document_publication_open.sql"));
  const submission = ["case", "sender", "request", digest];
  assert.equal(openPublication.get("local", "publisher", ...submission).byte_count, 1000);
  assert.equal(openPublication.get("local", "sender", ...submission).byte_count, 0);
  assert.equal(openPublication.get("other", "publisher", ...submission).byte_count, 0);
  assert.equal(openPublication.get("local", "publisher", ...submission.slice(0, 3), "b".repeat(64)).byte_count, 0);
  db.prepare(
    "INSERT INTO matter_publication_job VALUES ('local','publisher','case','sender','request',?,'contract',1,'Title')",
  ).run(digest);
  const overview = db.prepare(
    current ? source("./statements/matter_detail_price.sql") : source("./statements/matter_detail_tasks.sql"),
  );
  assert.equal(JSON.parse(overview.get("local", "publisher", "case").publication_task).pmd_sha256, digest);
  assert.equal(overview.get("local", "sender", "case").publication_task, "");
  const rendition = (format, page, character, bytes) => ({
    format, page, digest: character.repeat(64), bytes,
  });
  const assets = [
    rendition("pmd", 0, "a", 1000),
    rendition("pdf", 0, "b", 2000),
    rendition("html", 0, "c", 3000),
    rendition("page", 1, "d", 4000),
  ];
  const key = ["local", "publisher", "sender", "case", "request", "contract", 1, digest];
  const write = db.prepare(source("./statements/document_publication_record.sql"));
  const receipt = db.prepare(source("./statements/document_publication_receipt.sql"));
  const count = (table) => db.prepare(`SELECT count(*) AS count FROM ${table}`).get().count;
  assert.throws(() => write.run("other", ...key.slice(1), "Title", "Body", JSON.stringify(assets)), /authority/);
  for (const bad of [
    assets.slice(0, -1),
    assets.map((asset) => asset.format === "page" ? { ...asset, page: 2 } : asset),
    assets.map((asset) => asset.format === "pmd" ? { ...asset, bytes: 1001 } : asset),
    assets.map((asset) => asset.format === "pmd" ? { ...asset, digest: "e".repeat(64) } : asset),
    [...assets, assets[3]],
  ]) {
    assert.throws(() => write.run(...key, "Title", "Body", JSON.stringify(bad)));
    assert.equal(count("matter_document"), 0);
    assert.equal(count("matter_document_asset"), 0);
    assert.equal(count("matter_document_grant"), 0);
    assert.equal(count("matter_publication_receipt"), 0);
  }

  const manifest = JSON.stringify(assets);
  write.run(...key, "Title", "Body", manifest);
  write.run(...key, "Title", "Body", manifest);
  assert.equal(count("matter_document"), 1);
  assert.equal(overview.get("local", "publisher", "case").publication_task, "");
  assert.equal(count("matter_document_asset"), 4);
  assert.equal(count("matter_document_grant"), 1);
  assert.deepEqual({ ...receipt.get(...key) }, {
    document_id: "contract", revision: 1, pmd_sha256: digest,
  });
  assert.throws(() => write.run(...key, "Changed", "Body", manifest), /revision/);
  db.exec(`
    INSERT INTO matter_document_grant VALUES ('local','sender','case','contract',1);
    INSERT INTO matter_document_grant VALUES ('local','approver','case','contract',1);
    INSERT INTO matter_document_approval (tenant,actor,case_id,document_id,revision)
    SELECT tenant,actor,case_id,document_id,revision FROM matter_document_grant;
  `);
  const openDocument = db.prepare(source("./statements/matter_document.sql"));
  const openApproval = db.prepare(source("./statements/document_approval_open.sql"));
  const recordApproval = db.prepare(source("./statements/document_approval_record.sql"));
  const approvalReceipt = db.prepare(source("./statements/document_approval_receipt.sql"));
  for (const actor of ["publisher", "sender"]) {
    const input = ["local", actor, "case", "contract", 1];
    assert.equal(openApproval.get(...input).eligible, 0);
    assert.equal(openDocument.get(...input).approval_due, 0);
    assert.equal(recordApproval.run(...input, digest).changes, 0);
  }
  const approval = ["local", "approver", "case", "contract", 1];
  assert.equal(openApproval.get(...approval).eligible, 1);
  assert.equal(openDocument.get(...approval).approval_due, 1);
  assert.equal(openApproval.get(...approval).pmd_sha256, digest);
  assert.equal(recordApproval.run(...approval, "b".repeat(64)).changes, 0);
  assert.equal(recordApproval.run(...approval, digest).changes, 1);
  assert.equal(recordApproval.run(...approval, digest).changes, 0);
  assert.equal(approvalReceipt.get(...approval, digest).decision, "Approval recorded");
  assert.equal(openDocument.get(...approval).approval_due, 0);
  db.prepare("INSERT INTO matter_document(case_id,document_id,revision,title,pmd_sha256,body) VALUES ('case','contract',2,'Title',?,'Body')").run("c".repeat(64));
  assert.equal(approvalReceipt.get(...approval, digest), undefined);
  db.exec("DELETE FROM matter_document_grant");
  assert.equal(receipt.get(...key), undefined);
  write.run(...key, "Title", "Body", manifest);
  assert.equal(count("matter_document_grant"), 0);
  db.exec("DELETE FROM matter_publication_authority");
  assert.equal(receipt.get(...key), undefined);
  assert.throws(() => write.run(...key, "Title", "Body", manifest), /authority/);
  console.log("Publication atomicity, rendition validation, retry and authority passed.");
} finally {
  db.close();
}
