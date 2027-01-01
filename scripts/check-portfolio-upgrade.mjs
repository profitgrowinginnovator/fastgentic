import plans from "../sdk/tests/house-record-plan.cjs";
// Synthetic, offline compatibility test. Never accept an operator database.
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { backup, DatabaseSync } from "node:sqlite";

const retained = process.argv.includes("--retain-synthetic")
  ? mkdtempSync("target/portfolio-upgrade-")
  : null;

const sql = name => plans.lookup(new URL("../examples/house-buying/portfolio/",import.meta.url),name);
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
const documents = ["original", "reviewed"].map((name, i) => {
  const data = readFileSync(
    new URL(
      "../examples/house-buying/signing/documents/" + name + ".pmd",
      import.meta.url,
    ),
  );
  return {
    revision: i + 1,
    digest: createHash("sha256").update(data).digest("hex"),
    bytes: data.length,
  };
});

function seedDocuments(db, offset) {
  for (const { revision, digest, bytes } of documents) {
    db.prepare(
      "INSERT INTO matter_document(case_id,document_id,revision,title,pmd_sha256,body) VALUES ('sale-0','contract',?,'Contract',?,'Synthetic sale')",
    ).run(revision, digest);
    db.prepare(
      "INSERT INTO matter_document_asset VALUES ('sale-0','contract',?,'pmd',0,?,?)",
    ).run(revision, digest, bytes);
    db.prepare(
      "INSERT INTO matter_document_grant VALUES ('local',?,'sale-0','contract',?)",
    ).run(revision === 1 ? "buyer" : "seller", revision);
  }
  if (offset >= 1)
    db.exec(
      "INSERT INTO matter_document_review VALUES ('local','buyer','sale-0','contract',1,1),('local','seller','sale-0','contract',2,0)",
    );
}

function checkReviews(db, offset) {
  const reviews = db
    .prepare(
      "SELECT actor,revision,reviewed FROM matter_document_review ORDER BY revision",
    )
    .all()
    .map((row) => [row.actor, row.revision, row.reviewed]);
  assert.deepEqual(
    reviews,
    offset
      ? [
          ["buyer", 1, 1],
          ["seller", 2, 0],
        ]
      : [],
  );
  const current = db
    .prepare(
      "SELECT actor,revision,reviewed,pmd_sha256 FROM matter_document_review_current",
    )
    .all();
  assert.deepEqual(
    current.map((row) => [
      row.actor,
      row.revision,
      row.reviewed,
      row.pmd_sha256,
    ]),
    offset ? [["seller", 2, 0, documents[1].digest]] : [],
  );
}

function checkDocuments(db) {
  const asset = query(db, "matter_document_asset");
  for (const { revision, digest, bytes } of documents) {
    for (const [tenant, actor] of identities) {
      const result = asset.get(
        tenant,
        actor,
        "sale-0",
        "contract",
        revision,
        "pmd",
        0,
      );
      if (
        tenant === "local" &&
        actor === (revision === 1 ? "buyer" : "seller")
      ) {
        assert.equal(result.digest, digest);
        assert.equal(result.bytes, bytes);
      } else assert.equal(result, undefined);
    }
  }
}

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
  checkDocuments(db);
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

// Captured on a849c1ec before removing the three ungranted readers.
// Compare all five identities, including denied rows. The new reader
// explicitly pauses exchange on a pending offer (see the review record).
const historical = JSON.parse(
  readFileSync(
    new URL("../docs/cleanup/portfolio-views.json", import.meta.url),
  ),
);
function compare(reader, db) {
  const { columns, upgraded_sha256 } = historical[reader];
  const result = views(db, current);
  for (const { details } of result) {
    for (const [i, row] of details.entries()) {
      if (!row) continue;
      for (const name of columns) assert.ok(Object.hasOwn(row, name), name);
      details[i] = Object.fromEntries(columns.map((name) => [name, row[name]]));
    }
  }
  assert.equal(
    createHash("sha256").update(JSON.stringify(result)).digest("hex"),
    upgraded_sha256,
    reader,
  );
}

// Compare the actual tables, including row IDs and sequence counters,
// across the interrupted migration and the read-only rollback.
function contents(db, tables) {
  return tables.map((name) => {
    assert.match(name, /^[a-z][a-z0-9_]*$/);
    return db
      .prepare('SELECT rowid AS _rowid, * FROM "' + name + '" ORDER BY rowid')
      .all();
  });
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
  assert.equal(
    query(db, "matter_document_asset").get(
      "local",
      "buyer",
      "sale-0",
      "contract",
      1,
      "pmd",
      0,
    ),
    undefined,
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
      seedDocuments(source, offset);
    } finally {
      source.close();
    }
    const frozen = readFileSync(original);
    const pinned = open(original, true);
    try {
      const tables = pinned
        .prepare(
          "SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name",
        )
        .all()
        .map((row) => row.name);
      const before = contents(pinned, tables);
      checkDocuments(pinned);
      await backup(pinned, copy);
      const pending = steps.slice(offset);
      // Stop between schema commits, then replay from the same version.
      const partial = open(copy);
      try {
        for (const name of pending.slice(0, -1)) partial.exec(sql(name));
        assert.throws(() => query(partial, current), /no such (table|view)/);
        assert.deepEqual(contents(partial, tables), before);
        checkDocuments(partial);
      } finally {
        partial.close();
      }
      const candidate = open(copy);
      try {
        for (const name of pending) candidate.exec(sql(name));
        assert.deepEqual(contents(candidate, tables), before);
        compare(reader, candidate);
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
      // Reopening the upgraded database must retain committed decisions.
      const reopened = open(copy, true);
      try {
        checkDocuments(reopened);
        checkReviews(reopened, offset);
        assert.equal(
          query(reopened, current).get("local", "buyer", "sale-0")
            .accepted_price,
          "£620,000.00",
        );
        assert.equal(
          query(reopened, current).get("other", "buyer", "sale-0"),
          undefined,
        );
      } finally {
        reopened.close();
      }
      const verified = open(migrated, true);
      try {
        compare(reader, verified);
        checkReviews(verified, offset);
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
        assert.deepEqual(contents(rollback, tables), before);
        checkDocuments(rollback);
        assert.throws(() => query(rollback, current), /no such (table|view)/);
        if (offset) checkReviews(rollback, offset);
        await backup(rollback, join(dir, "retry.sqlite"));
      } finally {
        rollback.close();
      }
      const retry = open(join(dir, "retry.sqlite"));
      try {
        for (const name of pending) retry.exec(sql(name));
        compare(reader, retry);
      } finally {
        retry.close();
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
