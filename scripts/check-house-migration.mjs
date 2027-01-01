import plans from "../sdk/tests/house-record-plan.cjs";
import { installTransitions } from "../sdk/tests/record-transitions.mjs";
import compileGuard from "../sdk/tests/house-guard.cjs";
import { createHash } from "node:crypto";
import { installReceipts } from "../sdk/tests/record-receipts.mjs";
// Test only. Exercise historical readers without retired SQL files.
// Nothing in this scratch tree is signed, installed or used by a running demo.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { tmpdir } from "node:os";
import { backup, DatabaseSync } from "node:sqlite";
import { addDateProposals } from "../examples/house-buying/portal/date-records.mjs";

const root = "examples/house-buying/";
const retired = new Set(
  JSON.parse(readFileSync("docs/evidence/pc15/migration.json", "utf8"))
    .retired.filter(
      ({ path }) => path.startsWith(root) && path.endsWith(".sql"),
    )
    .map(({ path }) => path.slice(root.length)),
);
const checks = [
  "buyerfunding/review/check.mjs",
  "clearance/check.mjs",
  "knowledge/review/check.mjs",
  "signing/check.mjs",
  "portal/exchange-predicate-check.mjs",
  ...[
    "documents",
    "document-publication",
    "document-review",
    "offer-decisions",
    "settlement",
    "workspace-entry",
  ].map((name) => "portfolio/" + name + "-check.mjs"),
];
const scratch = mkdtempSync(join(tmpdir(), "house-migration-"));
const stage = join(scratch, root);
const read = (path) => readFileSync(join(stage, path), "utf8");
try {
  execFileSync(
    process.execPath,
    [
      "--test",
      "sdk/tests/house-record-plan.test.mjs",
      "sdk/tests/record-attestations.test.mjs",
    ],
    { stdio: "inherit", timeout: 30000 },
  );
  const compiler = "sdk/tests/house-record-plan.cjs";
  const plan = "sdk/tests/fixtures/house-review/plan.sql";
  mkdirSync(join(scratch, dirname(plan)), { recursive: true });
  copyFileSync(compiler, join(scratch, compiler));
  copyFileSync(plan, join(scratch, plan));
  const guard = "sdk/tests/house-guard.cjs";
  copyFileSync(guard, join(scratch, guard));
  const attest = "sdk/tests/record-attestations.mjs";
  copyFileSync(attest, join(scratch, attest));
  const tracked = execFileSync("git", ["ls-files", "-z", "--", root], {
    encoding: "utf8",
  });
  for (const file of tracked.split("\0").filter(Boolean)) {
    const path = file.slice(root.length);
    assert(!retired.has(path), "Unexpected retired statement " + path);
    if (
      !checks.includes(path) &&
      !path.endsWith(".pmd") &&
      !path.endsWith(".json")
    )
      continue;
    const dest = join(stage, path);
    mkdirSync(dirname(dest), { recursive: true });
    copyFileSync(file, dest);
  }
  const history = new Map(
    readFileSync("docs/evidence/pc07/legacy.tsv", "utf8")
      .split("\n")
      .map((line) => line.split("\t")),
  );
  for (const [dir, prefix] of [
    ["portfolio", "settlement"],
    ["clearance", "clearance"],
  ]) {
    const app = read(dir + "/application.json");
    for (const { step, name, text } of compileGuard(
      JSON.parse(read(dir + "/guard.json")),
    )) {
      const original =
        root + dir + "/statements/" + prefix + "_" + step + ".sql";
      assert.equal(
        createHash("sha256").update(text).digest("hex"),
        history.get(original),
        original,
      );
      assert(
        app.includes(JSON.stringify("sql:" + name)) &&
          app.includes(JSON.stringify(name)),
      );
    }
  }
  for (const name of ["sellerfirm", "coordinator"])
    plans.stage(join(stage, name), join(stage, name));
  for (const check of checks)
    execFileSync(process.execPath, [check], {
      cwd: stage,
      stdio: "inherit",
      timeout: 30000,
    });

  execFileSync(
    process.execPath,
    ["examples/federation/readiness-lease-check.mjs"],
    {
      stdio: "inherit",
      timeout: 30000,
    },
  );
  execFileSync(process.execPath, ["scripts/check-portfolio-upgrade.mjs"], {
    stdio: "inherit",
    timeout: 30000,
  });

  const prepared = new Set();
  const seller = new DatabaseSync(":memory:");
  try {
    seller.exec(plans.lookup(stage, "sellerfirm/schema"));
    installTransitions(
      join(stage, "sellerfirm/statements"),
      JSON.parse(read("sellerfirm/records.json")).capabilities,
      JSON.parse(read("sellerfirm/receipts.json")),
      JSON.parse(read("sellerfirm/transitions.json")),
    );
    installReceipts(
      join(stage, "sellerfirm/statements"),
      JSON.parse(read("sellerfirm/records.json")).capabilities,
      JSON.parse(read("sellerfirm/receipts.json")),
    );
    for (const name of ["application", "records"]) {
      const caps = JSON.parse(
        read("sellerfirm/" + name + ".json"),
      ).capabilities;
      for (const cap of Object.values(caps))
        for (const grant of cap.permissions ?? [])
          if (grant.startsWith("sql:")) {
            prepared.add(grant);
            seller.prepare(
              read("sellerfirm/statements/" + grant.slice(4) + ".sql"),
            );
          }
    }
    assert.equal(prepared.size, 16);
  } finally {
    seller.close();
  }

  // The public cursor trigger depends on the legacy date installer.
  addDateProposals(
    join(stage, "coordinator"),
    JSON.parse(read("coordinator/records.json")),
  );
  const database = join(stage, "cursor.sqlite");
  const snapshot = join(scratch, "snapshot.sqlite");
  const db = new DatabaseSync(database);
  const query = plans.lookup(stage, "portal/statements/assigned_case_get");
  try {
    db.exec(readFileSync(join(stage, "coordinator", "schema.sql"), "utf8"));
    db.exec(plans.lookup(stage, "portal/case-cursor"));
    db.exec(plans.lookup(stage, "portal/exchange-ready"));
    db.prepare(plans.lookup(stage, "coordinator/statements/exchange_set"));
    const insert = db.prepare("INSERT INTO sale VALUES(?,?,?,?)");
    insert.run("FG-CONV-001", "demo", "assigned", 62500000);
    insert.run("other", "demo", "unassigned", 62500000);
    const lookup = db.prepare(query);
    assert.equal(lookup.get("other"), undefined);
    assert.equal(lookup.get("FG-CONV-001").sequence, 1);
    await backup(db, snapshot);
    const propose = db.prepare(
      "INSERT INTO date_proposal VALUES('FG-CONV-001',1,'buyer',1,10)",
    );
    db.exec("BEGIN");
    propose.run();
    assert.equal(lookup.get("FG-CONV-001").sequence, 2);
    db.exec("ROLLBACK");
    assert.equal(lookup.get("FG-CONV-001").sequence, 1);
    propose.run();
    assert.throws(() => propose.run(), /UNIQUE constraint failed/);
    assert.equal(lookup.get("FG-CONV-001").sequence, 2);
  } finally {
    db.close();
  }
  const committed = new DatabaseSync(database, { readOnly: true });
  try {
    assert.equal(committed.prepare(query).get("FG-CONV-001").sequence, 2);
    assert.equal(
      committed.prepare("SELECT count(*) AS n FROM date_proposal").get().n,
      1,
    );
  } finally {
    committed.close();
  }
  const restored = join(scratch, "restored.sqlite");
  copyFileSync(snapshot, restored);
  const reopened = new DatabaseSync(restored, { readOnly: true });
  try {
    const lookup = reopened.prepare(query);
    assert.equal(lookup.get("FG-CONV-001").sequence, 1);
    assert.equal(lookup.get("other"), undefined);
    assert.equal(
      reopened.prepare("SELECT count(*) AS n FROM date_proposal").get().n,
      0,
    );
    assert.equal(reopened.prepare("SELECT count(*) AS n FROM sale").get().n, 2);
    assert.deepEqual(reopened.prepare("PRAGMA foreign_key_check").all(), []);
    assert.equal(
      reopened.prepare("PRAGMA integrity_check").get().integrity_check,
      "ok",
    );
  } finally {
    reopened.close();
  }
  console.log(
    "Seller statement preparation and assigned case cursor rollback, replay rejection and snapshot restore passed.",
  );
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
