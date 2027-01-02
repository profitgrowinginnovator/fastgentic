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
  db.exec(source("./workspace-entry"));
  db.exec(source("./document-submissions"));
  db.exec(source("./documents"));
  db.exec(source("./document-assets"));
  db.exec(source("./document-publications"));
  db.exec(source("./document-reviews"));
  db.exec(source("./document-approvals"));
  db.exec(source("./settlement-tasks"));
  db.exec(source("./offer-decisions"));
  db.exec(source("./workspace-entry"));
  db.prepare("INSERT INTO sale VALUES (?, ?, ?, ?)").run(
    "sample",
    "Example title",
    "18 Willow Avenue",
    62500000,
  );

  const assign = db.prepare(
    "INSERT INTO matter_assignment(tenant,actor,case_id) VALUES (?,?,'sample')",
  );
  const register = db.prepare(
    "INSERT INTO matter_workspace_entry VALUES ('local',?,'sample',?)",
  );
  assign.run("local", "buyer");
  assign.run("local", "seller");
  assign.run("local", "estate-agent");
  assign.run("other", "buyer");
  register.run("buyer", "buyer");
  register.run("seller", "seller");
  assert.throws(() => register.run("missing", "seller"), /FOREIGN KEY/);
  const entry = db.prepare(source("./statements/workspace_entry"));
  const detail = db.prepare(
    source("./statements/matter_detail_price"),
  );
  assert.equal(entry.get("local", "buyer").workspace_title, "Your purchase");
  assert.equal(entry.get("local", "buyer").case_id, "sample");
  assert.equal(entry.get("local", "seller").workspace_title, "Your sale");
  assert.equal(entry.get("local", "estate-agent").layout, "portfolio");
  assert.equal(entry.get("other", "buyer").case_id, "");
  assert.match(
    detail.get("local", "seller", "sample").next_step,
    /instruction has yet to be recorded/,
  );
  db.prepare(
    "INSERT INTO participant VALUES ('sample','seller','seller',?,?,1,2)",
  ).run("a".repeat(64), "confirmed");
  assert.match(
    detail.get("local", "seller", "sample").next_step,
    /Legal checks are in progress/,
  );
  db.exec("INSERT INTO matter_document_request VALUES ('local','seller','sample','contract',1)");
  assert.equal(detail.get("local", "seller", "sample").submission_request, "contract");
  assert.equal(detail.get("local", "buyer", "sample").submission_request, "");
  assert.equal(detail.get("other", "buyer", "sample").submission_request, "");
  db.prepare(source("./statements/document_submission_record")).run(
    "local", "seller", "sample", "contract", "a".repeat(64), 1024,
  );
  assert.equal(detail.get("local", "seller", "sample").submission_request, "");
  db.exec(
    "DELETE FROM matter_assignment WHERE tenant='local' AND actor='buyer'",
  );
  assert.equal(entry.get("local", "buyer").case_id, "");
  assert.equal(detail.get("local", "buyer", "sample"), undefined);
  console.log(
    "Buyer, seller and professional entry, next steps, tenant separation and revocation passed.",
  );
} finally {
  db.close();
}
