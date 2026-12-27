// Run after stopping the gateway. This audit has no write access.
import { DatabaseSync } from "node:sqlite";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { verifyDelivery } from "./house-auto-delivery.mjs";
import { verifyReceipt } from "./house-signature-proofs.mjs";
const [root, remote, variant] = process.argv.slice(2);
const prepared = variant === "--prepared";
const extended = prepared || variant === "--portfolio";
const project = join(
  root,
  prepared ? "workspace/project" : "session/workspace/project",
);
const db = new DatabaseSync(join(project, "sql/business.sqlite"), {
  readOnly: true,
});
const rows = (query) => db.prepare(query).all();
const assignments = JSON.parse(
  readFileSync(join(project, "public-signers.json")),
);
assert.deepEqual(
  assignments.map((x) => x.subject.format),
  ["docx", "pmd"],
);
assert.deepEqual(
  rows(
    "SELECT revision,price_pence,status FROM offer WHERE case_id='CASE-01' ORDER BY revision",
  ).map((x) => [x.revision, x.price_pence, x.status]),
  [
    [1, 63500000, "superseded"],
    [2, 62500000, "accepted"],
  ],
);
assert.deepEqual(
  rows(
    "SELECT actor,perspective FROM matter_offer_decision WHERE tenant='local' AND case_id='CASE-01' AND price_pence=62500000 AND revision=2 AND decision='accept_price' ORDER BY rowid",
  ).map((x) => [x.actor, x.perspective]),
  [
    ["buyer", "buyer"],
    ["seller", "seller"],
  ],
);
assert.equal(
  rows(
    "SELECT * FROM case_event WHERE case_id='CASE-01' AND revision=2 AND event='offer_accepted' AND price_pence=62500000",
  ).length,
  1,
);
assert(assignments.every((a) => a.subject.revision === 2));
const legal = "buyer_conveyancer",
  peer = "seller_conveyancer";
assert.deepEqual(
  rows("SELECT actor,event FROM clearance_decision ORDER BY rowid").map((x) => [
    x.actor,
    x.event,
  ]),
  [
    [peer, "respond"],
    [legal, "clear"],
    ["buyer", "consent"],
    ["seller", "consent"],
    [legal, "funds"],
  ],
);
assert.deepEqual(
  rows(
    "SELECT actor,event FROM matter_decision JOIN completion_event USING(case_id,revision,event,evidence) ORDER BY matter_decision.rowid",
  ).map((x) => [x.actor, x.event]),
  [
    [legal, "exchanged"],
    [legal, "completed"],
    ["estate_agent", "keys_released"],
    [legal, "registered"],
  ],
);
assert.equal(rows("SELECT * FROM pending_delivery").length, 0);
assert.equal(rows("SELECT * FROM matter_ready").length, 0);
assert.equal(rows("SELECT * FROM clearance_ready").length, 0);
assert.equal(
  rows(
    "SELECT * FROM portfolio_matter WHERE stage='Registered'" +
      (extended ? " AND case_id='CASE-01'" : ""),
  ).length,
  1,
);
assert.equal(
  rows("SELECT * FROM completion_calendar WHERE due_day=20830 AND reached=1")
    .length,
  1,
);
assert.deepEqual(rows("PRAGMA foreign_key_check"), []);
const proof = db.prepare(
  "SELECT proof,digest FROM signature_receipt WHERE task=? AND actor=?",
);
const receiverKey = join(project, "dispatch/receiver-key");
assert.deepEqual(
  readFileSync(receiverKey),
  readFileSync(
    prepared
      ? join(project, "enrolment/receiver-key")
      : join(remote, "receiver-key"),
  ),
);
assert.equal(readdirSync(join(remote, "inbox")).length, 2);
for (const a of assignments) {
  verifyReceipt(
    a,
    "peer",
    proof.get(a.subject.task, a.peer),
    proof.get(a.subject.task, a.author),
  );
  verifyDelivery(remote, a, db, receiverKey);
}
const [word, print] = assignments.map((a) => a.subject.task);
const acknowledgements = db.prepare(
  "SELECT digest FROM delivery_receipt WHERE task=?",
);
assert.deepEqual(
  rows("SELECT evidence FROM clearance_decision ORDER BY rowid").map(
    (x) => x.evidence,
  ),
  [word, print, print, print, print].map(
    (task) => acknowledgements.get(task).digest,
  ),
);
assert.deepEqual(
  rows("SELECT evidence FROM matter_decision ORDER BY rowid").map(
    (x) => x.evidence,
  ),
  [word, print].flatMap((task) =>
    [legal, peer].map((actor) => proof.get(task, actor).digest),
  ),
);
for (const table of ["clearance_decision", "matter_decision"]) {
  assert.equal(
    rows(
      "SELECT * FROM " +
        table +
        " WHERE tenant<>'local' OR case_id<>'CASE-01' OR revision<>2",
    ).length,
    0,
  );
}
assert.equal(rows("SELECT * FROM signature_receipt").length, 4);
assert.equal(rows("SELECT * FROM delivery_receipt").length, 2);
assert.equal(rows("SELECT * FROM sale").length, extended ? 13 : 30);
assert.equal(
  rows(
    "SELECT * FROM completion_event" +
      (extended ? " WHERE case_id='CASE-01'" : ""),
  ).length,
  4,
);
assert.equal(
  rows("SELECT * FROM participant WHERE earliest=20830 AND latest=20830")
    .length,
  2,
);
db.close();
console.log(
  "DOCX and PMD receipts, authorised decisions and registration verified",
);
const journal = new DatabaseSync(join(project, "state/executions.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(
    journal.prepare("PRAGMA integrity_check").get().integrity_check,
    "ok",
  );
  for (const [table, field, value] of [
    ["executions", "status", "Completed"],
    ["effects", "state", "receipt"],
  ]) {
    const counts = journal
      .prepare(
        "SELECT count(*) AS total, sum(" +
          field +
          "=?) AS finished FROM " +
          table,
      )
      .get(value);
    assert(counts.total > 0);
    assert.equal(counts.total, counts.finished);
    console.log(counts.total, table, value);
  }
} finally {
  journal.close();
}
