// Synthetic sale only. Read-only source handles, private disposable backups.
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { backup, DatabaseSync } from "node:sqlite";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { verifyPassage, verifyDelivery } from "./house-auto-delivery.mjs";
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
// Check the sale independently of the UI and of the simulation's progress feed.
if (prepared) {
  const plan = rows(
    "SELECT p.price,s.lender,s.buyer,s.fees,s.redemption,s.proceeds,s.deposit FROM clearance_plan p JOIN settlement s USING(case_id,revision) WHERE p.tenant='local' AND p.case_id='CASE-01' AND p.revision=2",
  );
  assert.equal(plan.length, 1);
  const { price, lender, buyer, fees, redemption, proceeds, deposit } = plan[0];
  assert.deepEqual(
    [price, lender, buyer, fees, deposit],
    [62500000, 50000000, 12700000, 200000, 6250000],
  );
  assert.equal(lender + buyer, price + fees);
  assert.equal(redemption + proceeds, price);
  const profile = JSON.parse(readFileSync(join(project, "profile.json")));
  if (profile.public["matter_portfolio.buyer_findings"]) {
    const executions = new DatabaseSync(join(project, "state/executions.sqlite"), { readOnly: true });
    const work = new DatabaseSync(join(project, "workforce/workforce.db"), {
      readOnly: true,
    });
    try {
      const receipts = work
        .prepare(
          "SELECT actor,digest,json_extract(reply,'$.execution') AS execution FROM review_receipt WHERE tenant='local' AND request_id LIKE 'finding:%'",
        )
        .all();
      assert.equal(receipts.length, 6);
      assert.equal(new Set(receipts.map((r) => r.execution)).size, 6);
      for (const { runner, starts } of profile.continuations.activated) {
        const side = runner === "buyer_service" ? "buyer" : "seller";
        assert.equal(runner, side + "_service");
        const reader = side + "_conveyancer";
        assert.equal(starts.length, 3);
        for (const start of starts) {
          const { key, evidence } = start;
          assert.match(evidence.publication, /^[0-9a-f]{64}$/);
          const binding = createHash("sha256")
            .update(JSON.stringify(["local", runner, reader, key]))
            .digest("hex");
          const matches = receipts.filter(
            (r) => r.actor === runner && r.digest === binding && r.execution,
          );
          assert.equal(matches.length, 1);
          receipts.splice(receipts.indexOf(matches[0]), 1);
          const row = executions.prepare(
            "SELECT record FROM executions WHERE tenant='local' AND id=? AND status='Completed'",
          ).get(matches[0].execution);
          assert.ok(row, "missing completed finding");
          const record = JSON.parse(row.record);
          assert.ok(record.actor === runner && record.route === start.route &&
            record.contract === start.contract &&
            record.input_json === JSON.stringify(start.input), "unexpected finding input");
          const directory = evidence.submission ? "incoming" : "publications";
          verifyPassage(start, side, readFileSync(join(project, directory, evidence.publication)));
          if (evidence.submission) {
            const submission = db
              .prepare(
                "SELECT pmd_sha256 FROM matter_document_submission WHERE tenant='local' AND actor=? AND case_id='CASE-01' AND request_id=?",
              )
              .all(side, evidence.submission.input.request_id);
            assert.equal(submission.length, 1);
            assert.equal(submission[0].pmd_sha256, evidence.publication);
            if (side === "buyer") {
              assert.equal(
                evidence.publication,
                "568fc6f644a3435b2ff26f5f6504b28e7d6b35549525821f62f9a8730255f5d7",
              );
              assert.equal(buyer, 10200000 + 2500000);
            }
          } else {
            const docs = db
              .prepare(
                "SELECT document_id,revision,reviewed FROM matter_document_review_current WHERE tenant='local' AND actor=? AND case_id='CASE-01' AND pmd_sha256=?",
              )
              .all(reader, evidence.publication);
            assert.equal(docs.length, 1);
            const row = docs[0];
            if (row.document_id === "terms") assert.equal(row.revision, 2);
            else
              assert.deepEqual(
                [row.document_id, row.revision, row.reviewed],
                [side === "buyer" ? "lender" : "fixtures", 1, 1],
              );
          }
        }
      }
      assert.equal(receipts.length, 0);
      console.log(
        "Validated six private findings and their executed passages, exact document revisions and the synthetic gifted contribution",
      );
    } finally {
      executions.close();
      work.close();
    }
  }
}
if (prepared) {
  await verifyBackup(db, [
    "signature_receipt", "delivery_receipt", "matter_decision",
    "clearance_decision", "matter_offer_decision", "case_event",
  ], (restored) => {
    const signatures = restored.prepare("SELECT proof,digest FROM signature_receipt WHERE task=? AND actor=?");
    for (const a of assignments) {
      const peer = signatures.get(a.subject.task, a.peer);
      const author = signatures.get(a.subject.task, a.author);
      verifyReceipt(a, "peer", peer, author);
      const other = assignments.find((item) => item.subject.task !== a.subject.task);
      verifyRejectedProofs(a, peer, author, signatures.get(other.subject.task, other.author));
      verifyDelivery(remote, a, restored, receiverKey);
    }
  });
}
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
  if (prepared) {
    const roles = journal.prepare(`
      SELECT json_extract(e.record, '$.actor') actor,
             json_extract(e.record, '$.route') route, e.status,
             count(f.effect_id) effects,
             sum(CASE WHEN f.state='receipt' THEN 1 ELSE 0 END) receipts
      FROM executions e LEFT JOIN effects f ON f.tenant=e.tenant AND f.execution=e.id
      GROUP BY e.tenant,e.id
    `).all();
    verifySaleRoles(roles);
    if (process.env.FASTGENTIC_TEST_INTERACTIVE === "1" &&
        JSON.parse(readFileSync(join(project, "profile.json"))).public["matter_portfolio.buyer_findings"]) {
      // These human choices complete without calling a provider. Total
      // receipt counts alone cannot detect an omitted or repeated choice.
      for (const [route, owner] of Object.entries({
        funding_instruction: "buyer",
        fixture_instruction: "seller",
        fixture_reply: "buyer",
        fixture_revision: "seller",
      })) {
        assert.deepEqual(roles.filter(row => row.route === route)
          .map(row => [row.actor, row.status, row.effects]),
          [[owner, "Completed", 0]], route);
      }
      console.log("Verified all four client instructions without provider effects");
    }
    // Synthetic evidence only. Compare completed work by route without
    // emitting execution IDs, inputs, credentials or document contents.
    const summary = new Map();
    for (const { route, effects, receipts } of roles) {
      assert.match(route, /^[a-z][a-z0-9_]*$/);
      assert.equal(effects, receipts);
      const counts = summary.get(route) ?? { executions: 0, receipts: 0 };
      counts.executions++;
      counts.receipts += receipts;
      summary.set(route, counts);
    }
    for (const route of [...summary.keys()].sort()) {
      const { executions, receipts } = summary.get(route);
      console.log("Sale route", route, executions, receipts);
    }
    await verifyBackup(journal, ["executions", "effects", "events", "outbox", "timers"]);
    console.log("Verified the five participants and exactly one execution per assigned decision");
  }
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

// The two prepared five-party rehearsals must assign the same core decisions.
// Compare execution ownership separately from variable workspace read counts.

function verifySaleRoles(rows) {
  const expected = {
    consent: ["buyer", "seller"],
    price_review: ["buyer", "seller"],
    review: ["buyer_conveyancer", "seller_conveyancer"],
    respond: ["seller_conveyancer"],
    sign_revision: ["buyer_conveyancer", "buyer_conveyancer"],
    countersign_revision: ["seller_conveyancer", "seller_conveyancer"],
    release_keys: ["estate_agent"],
  };
  for (const route of ["clear", "exchange", "funds", "complete", "register"])
    expected[route] = ["buyer_conveyancer"];

  for (const [route, actors] of Object.entries(expected)) {
    const actual = rows.filter(row => row.route === route);
    assert.equal(actual.length, actors.length, route);
    for (const row of actual) {
      assert.equal(row.status, "Completed", route);
      assert.ok(row.receipts > 0, route);
      assert.equal(row.effects, row.receipts, route);
    }
    assert.deepEqual(actual.map(row => row.actor).sort(), actors, route);
  }
}

// Each store has its own read snapshot. No cross-store atomicity is implied.
async function verifyBackup(source, tables, check) {
  const dir = mkdtempSync(join(tmpdir(), "sale-restore-"));
  const path = join(dir, "snapshot.sqlite");
  try {
    source.exec("BEGIN");
    try {
      await backup(source, path);
      const restored = new DatabaseSync(path, { readOnly: true });
      try {
        assert.equal(restored.prepare("PRAGMA integrity_check").get().integrity_check, "ok");
        assert.deepEqual(restored.prepare("PRAGMA foreign_key_check").all(), []);
        for (const table of tables) {
          const fingerprint = (store) => {
            const hash = createHash("sha256");
            const statement = store.prepare("SELECT * FROM " + table + " ORDER BY rowid");
            statement.setReadBigInts(true);
            for (const row of statement.iterate())
              hash.update(JSON.stringify(row, (_, value) => typeof value === "bigint" ? { integer: String(value) } : value) + "\n");
            return hash.digest("hex");
          };
          assert.ok(fingerprint(source) === fingerprint(restored), table);
        }
        check?.(restored);
        console.log("Verified reopened sale snapshot", tables.join(", "));
      } finally {
        restored.close();
      }
    } finally {
      source.exec("ROLLBACK");
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

// Mutate only in-memory copies. A valid proof for a different document
// must not satisfy this countersignature, even if both firms are the same.
function verifyRejectedProofs(assignment, peer, author, otherApproval) {
  assert.notEqual(author.digest, otherApproval.digest);
  const reject = (subject, approval, countersignature) =>
    assert.throws(
      () => verifyReceipt(subject, "peer", countersignature, approval),
      { code: "ERR_ASSERTION" },
    );
  reject(assignment, otherApproval, peer);
  reject(assignment, author, author);
  reject({ ...assignment, tenant: assignment.tenant + "-other" }, author, peer);
  reject({ ...assignment, peer: assignment.author }, author, peer);
  for (const revision of ["original", "reviewed"]) {
    const subject = { ...assignment.subject, [revision]: "0".repeat(64) };
    reject({ ...assignment, subject }, author, peer);
  }
  // The outer checksum alone is insufficient. Change the signed content
  // while retaining the original signature and recompute that checksum.
  const envelope = JSON.parse(peer.proof);
  const proof = JSON.stringify({ ...envelope, document: envelope.document + " " });
  const digest = createHash("sha256").update(proof).digest("hex");
  reject(assignment, author, { proof, digest });
  console.log("Rejected seven substituted proofs or bindings", assignment.subject.format);
}
