// Synthetic, offline compatibility test. Never accept an operator database.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { backup, DatabaseSync } from "node:sqlite";

const retained = process.argv.includes("--retain-synthetic")
  ? mkdtempSync("target/portfolio-upgrade-")
  : null;

const sql = (name) =>
  readFileSync(
    new URL(
      "../examples/house-buying/portfolio/" + name + ".sql",
      import.meta.url,
    ),
    "utf8",
  );
const base = [
  "../coordinator/schema",
  "membership",
  "workspace-entry",
  "documents",
  "document-assets",
  "document-submissions",
  "document-publications",
];
const steps = [
  "document-reviews",
  "document-approvals",
  "settlement-tasks",
  "offer-decisions",
];
const current = "matter_detail_price";
const identities = [
  ["local", "buyer"],
  ["local", "seller"],
  ["local", "firm"],
  ["other", "buyer"],
  ["local", "unassigned"],
];
const query = (db, id) => db.prepare(sql("statements/" + id));
function seed(db) {
  const sale = db.prepare("INSERT INTO sale VALUES (?, 'Title', ?, 62500000)");
  const assign = db.prepare(
    "INSERT INTO matter_assignment(tenant,actor,case_id) VALUES (?,?,?)",
  );
  for (let n = 0; n < 28; n++) {
    const id = "sale-" + n;
    sale.run(id, "Address " + n);
    assign.run("local", "firm", id);
  }
  for (const party of ["buyer", "seller"]) {
    assign.run("local", party, "sale-0");
    db.prepare(
      "INSERT INTO matter_workspace_entry VALUES ('local',?,'sale-0',?)",
    ).run(party, party);
    db.prepare("INSERT INTO participant VALUES ('sale-0',?,?,?,?,1,?)").run(
      party,
      party,
      party,
      party,
      party === "buyer" ? 5 : 10,
    );
  }
  assign.run("other", "buyer", "sale-1");
  const proposal = db.prepare(
    sql("../coordinator/statements/receive_proposal"),
  );
  assert.equal(proposal.run("sale-0", 2, 62000000).changes, 1);
  db.exec(
    "INSERT INTO matter_document_request VALUES ('local','seller','sale-0','contract',1)",
  );
}

function views(db, reader) {
  const page = query(db, "matter_page");
  const entry = query(db, "workspace_entry");
  const detail = query(db, reader);
  return identities.map(([tenant, actor]) => {
    const first = page.all(tenant, actor, 0);
    const rows =
      first.length === 26
        ? [...first.slice(0, 25), ...page.all(tenant, actor, first[24].id)]
        : first;
    const expected = actor === "firm" ? 28 : actor === "unassigned" ? 0 : 1;
    assert.equal(first.length, Math.min(26, expected));
    assert.equal(rows.length, expected);
    assert.deepEqual(
      rows.map((r) => r.case_id),
      Array.from(
        { length: expected },
        (_, i) => "sale-" + (tenant === "other" ? 1 : i),
      ),
    );
    assert.equal(page.all(tenant, actor, rows.at(-1)?.id ?? 0).length, 0);
    const details = Array.from({ length: 28 }, (_, n) => {
      const id = "sale-" + n;
      const row = detail.get(tenant, actor, id);
      const allowed =
        actor === "firm" ||
        (expected === 1 && n === (tenant === "other" ? 1 : 0));
      assert.equal(Boolean(row), allowed);
      if (row) {
        assert.equal(row.case_id, id);
        assert.equal(
          row.submission_request,
          actor === "seller" ? "contract" : "",
        );
      }
      return row;
    });
    return { rows, details, entry: entry.get(tenant, actor) };
  });
}

function compare(previous, next) {
  for (const [i, before] of previous.entries()) {
    assert.deepEqual(next[i].rows, before.rows);
    assert.deepEqual(next[i].entry, before.entry);
    for (const [n, detail] of before.details.entries()) {
      const after = next[i].details[n];
      if (!detail) assert.equal(after, undefined);
      else
        for (const [key, value] of Object.entries(detail))
          assert.equal(
            after[key],
            key === "next_step" && detail.case_id === "sale-0"
              ? "A revised offer is awaiting a decision. Exchange is paused."
              : value,
            key,
          );
    }
  }
}

function verifyDecision(db) {
  const lookup = query(db, current);
  for (const party of ["buyer", "seller"]) {
    const task = lookup.get("local", party, "sale-0");
    assert.match(task.price_summary, /£620,000.00/);
    assert.ok(task.price_task);
  }
  assert.equal(lookup.get("local", "firm", "sale-0").price_task, "");
  const vote = query(db, "price_record");
  const accept = (tenant, actor, rev = 2) =>
    vote.run(tenant, actor, "sale-0", rev, 62000000, actor, "accept_price")
      .changes;
  assert.equal(accept("other", "buyer"), 0);
  assert.equal(accept("local", "buyer", 1), 0);
  assert.equal(accept("local", "buyer"), 1);
  assert.equal(accept("local", "buyer"), 0);
  db.exec(
    "SAVEPOINT revoke; DELETE FROM matter_assignment WHERE tenant='local' AND actor='buyer'",
  );
  assert.equal(accept("local", "seller"), 0);
  db.exec("ROLLBACK TO revoke; RELEASE revoke");
  assert.equal(accept("local", "seller"), 1);
  assert.equal(accept("local", "seller"), 0);
  const detail = query(db, current);
  for (const party of ["buyer", "seller", "firm"])
    assert.equal(
      detail.get("local", party, "sale-0").accepted_price,
      "£620,000.00",
    );
  assert.equal(
    db
      .prepare(
        "SELECT count(*) AS n FROM case_event WHERE case_id='sale-0' AND event='offer_accepted' AND revision=2",
      )
      .get().n,
    1,
  );
}

async function upgrade(reader, offset) {
  const dir = mkdtempSync(join(tmpdir(), "portfolio-upgrade-"));
  const original = join(dir, "pinned.sqlite");
  const copy = join(dir, "candidate.sqlite");
  const restored = join(dir, "rollback.sqlite");
  const migrated = join(dir, "verified.sqlite");
  const open = (path, readOnly = false) =>
    new DatabaseSync(path, { readOnly, enableForeignKeyConstraints: true });
  try {
    const source = open(original);
    try {
      for (const name of [...base, ...steps.slice(0, offset)])
        source.exec(sql(name));
      seed(source);
    } finally {
      source.close();
    }
    const frozen = readFileSync(original);
    const pinned = open(original, true);
    try {
      const before = views(pinned, reader);
      await backup(pinned, copy);
      const pending = steps.slice(offset);
      // Stop between schema commits, then replay from the same version.
      const partial = open(copy);
      try {
        for (const name of pending.slice(0, -1)) partial.exec(sql(name));
        assert.throws(() => query(partial, current), /no such (table|view)/);
        assert.deepEqual(views(partial, reader), before);
      } finally {
        partial.close();
      }
      const candidate = open(copy);
      try {
        for (const name of pending) candidate.exec(sql(name));
        compare(before, views(candidate, current));
        // Keep verification votes separate from the migrated pending offer.
        await backup(candidate, migrated);
        verifyDecision(candidate);
        for (const name of pending) candidate.exec(sql(name));
        assert.equal(
          query(candidate, current).get("local", "buyer", "sale-0")
            .accepted_price,
          "£620,000.00",
        );
        assert.deepEqual(
          candidate.prepare("PRAGMA foreign_key_check").all(),
          [],
        );
        assert.equal(
          candidate.prepare("PRAGMA integrity_check").get().integrity_check,
          "ok",
        );
      } finally {
        candidate.close();
      }
      // Rolling the reader back on the expanded schema must retain new work.
      const oldReader = open(copy, true);
      try {
        assert.equal(
          query(oldReader, reader).get("local", "buyer", "sale-0")
            .accepted_price,
          "£620,000.00",
        );
        assert.equal(
          query(oldReader, reader).get("other", "buyer", "sale-0"),
          undefined,
        );
      } finally {
        oldReader.close();
      }
      const verified = open(migrated, true);
      try {
        compare(before, views(verified, current));
        assert.equal(
          verified
            .prepare("SELECT count(*) AS n FROM matter_offer_decision")
            .get().n,
          0,
        );
        assert.deepEqual(
          verified.prepare("PRAGMA foreign_key_check").all(),
          [],
        );
        assert.equal(
          verified.prepare("PRAGMA integrity_check").get().integrity_check,
          "ok",
        );
        if (retained)
          await backup(verified, join(retained, reader + ".sqlite"));
      } finally {
        verified.close();
      }
      // The candidate's decisions are synthetic. Rollback uses the untouched
      // source and never copies candidate decisions into an earlier release.
      await backup(pinned, restored);
      const rollback = open(restored, true);
      try {
        assert.deepEqual(views(rollback, reader), before);
      } finally {
        rollback.close();
      }
    } finally {
      pinned.close();
    }
    assert.deepEqual(readFileSync(original), frozen);
    console.log(reader + " upgraded and restored with 28 synthetic matters");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
for (const [reader, offset] of [
  ["matter_detail", 0],
  ["matter_detail_tasks", 2],
  ["matter_detail_sale", 3],
])
  await upgrade(reader, offset);
if (retained) console.log("Verified synthetic copies", retained);
