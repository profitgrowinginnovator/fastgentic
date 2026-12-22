// Read-only inspection of a fresh factory installation, before HTTP startup.
import { DatabaseSync } from "node:sqlite";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
const extended = process.argv[3] === "--portfolio";
const project = join(process.argv[2], "session/workspace/project");
assert.deepEqual(readdirSync(join(project, "..", "invitations")).sort(), [
  "buyer",
  "buyer_conveyancer",
  "estate_agent",
  "seller",
  "seller_conveyancer",
]);
assert.equal(
  readFileSync(join(project, "delivery-client/delegate")).length,
  64,
);
const assignments = JSON.parse(
  readFileSync(join(project, "public-signers.json")),
);
assert.deepEqual(
  assignments.map((a) => a.subject.format),
  ["docx", "pmd"],
);
const db = new DatabaseSync(join(project, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  const rows = (q) => db.prepare(q).all();
  assert.deepEqual(rows("PRAGMA foreign_key_check"), []);
  assert.equal(rows("SELECT * FROM signature_assignment").length, 2);
  assert.equal(
    rows("SELECT * FROM signature_dispatch").length,
    existsSync(join(project, "transport-public.json")) ? 2 : 0,
  );
  for (const a of assignments) {
    const s = a.subject;
    assert.equal(s.revision, 2);
    assert(Number.isSafeInteger(a.expires_ms) && a.expires_ms > Date.now());
    assert.deepEqual(
      {
        ...db
          .prepare("SELECT * FROM signature_assignment WHERE task=?")
          .get(s.task),
      },
      {
        task: s.task,
        tenant: a.tenant,
        case_id: s.resource,
        revision: s.revision,
        author: a.author,
        peer: a.peer,
        purpose: s.purpose,
        format: s.format,
        original: s.original,
        reviewed: s.reviewed,
        expires_ms: a.expires_ms,
        revoked: 0,
      },
    );
  }
  assert.equal(rows("SELECT * FROM matter_price_review").length, 2);
  assert.equal(rows("SELECT * FROM active_deal").length, extended ? 12 : 29);
  assert.equal(
    rows("SELECT * FROM active_deal WHERE case_id='CASE-01'").length,
    0,
  );
  if (extended) {
    assert.equal(rows("SELECT * FROM sale").length, 13);
    assert.equal(rows("SELECT * FROM matter_document_request").length, 2);
    assert.equal(rows("SELECT * FROM matter_document").length, 18);
    assert.equal(
      rows(
        "SELECT * FROM matter_document_grant WHERE actor='estate_agent' AND document_id IN ('lender','fixtures')",
      ).length,
      0,
    );
    assert.equal(
      rows(
        "SELECT actor FROM matter_assignment GROUP BY actor HAVING COUNT(*)=9",
      ).length,
      3,
    );
  }
  for (const table of [
    "signature_due",
    "signature_receipt",
    "delivery_receipt",
    "matter_ready",
    "clearance_ready",
    "matter_offer_decision",
    "completion_event",
  ])
    assert.equal(
      rows(
        "SELECT * FROM " +
          table +
          (extended && table === "completion_event"
            ? " WHERE case_id='CASE-01'"
            : ""),
      ).length,
      0,
      table,
    );
  console.log(
    "Verified preinstalled assignments and pending price. Signing blocked.",
  );
} finally {
  db.close();
}
