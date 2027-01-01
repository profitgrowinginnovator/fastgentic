import plans from "./house-record-plan.cjs";
import { specialistWrite } from "./house-funding.mjs";
import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import {
  readFileSync,
  writeFileSync,
  mkdtempSync,
  mkdirSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import { attestations, installAttestations } from "./record-attestations.mjs";
import { installReviewSupport } from "../../examples/house-buying/portal/review-support.mjs";
const root = new URL(
  "../../examples/house-buying/buyerfunding/",
  import.meta.url,
);
const load = (file) => JSON.parse(readFileSync(new URL(file, root)));
const sha = (data) => createHash("sha256").update(data).digest("hex");
test("historical attestation pairs retain independent authority with scoped support", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "attest-"));
  const db = new DatabaseSync(":memory:");
  t.after(() => {
    db.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const app = load("application.json"),
    plan = load("attestations.json");
  const statements = join(dir, "statements");
  mkdirSync(statements);
  writeFileSync(join(dir, "schema.sql"),plans.lookup(root,"schema"));
  const history = new Map(
    readFileSync(
      new URL("../../docs/evidence/pc07/legacy.tsv", import.meta.url),
      "utf8",
    )
      .split("\n")
      .map((row) => row.split("\t")),
  );
  const pairs = installAttestations(statements, app.capabilities, plan);
  for (const [action, pair] of pairs)
    for (const [i, { sql }] of pair.entries())
      assert.equal(
        sha(sql),
        history.get(
          "examples/house-buying/buyerfunding/statements/" +
            action +
            (i ? "_receipt" : "_apply") +
            ".sql",
        ),
      );
  installReviewSupport(dir, app);
  db.exec(readFileSync(join(dir, "schema.sql"), "utf8"));
  db.exec("CREATE TABLE funding_agreement(case_id,revision,price_pence)");
  const gift = db
    .prepare("SELECT * FROM review_requirement WHERE finding=?")
    .get(plan.partition);
  db.exec("BEGIN");
  assert.equal(
    specialistWrite(db).run(
      gift.case_id,
      1,
      gift.finding,
      gift.version,
      gift.digest,
      "a".repeat(64),
    ).changes,
    1,
  );
  db.exec("ROLLBACK");
  const commands = (name) =>
    app.capabilities[name].config.statements.map(({ id }) => {
      assert(app.capabilities[name].permissions.includes("sql:" + id));
      const sql = readFileSync(join(statements, id + ".sql"), "utf8");
      assert.equal(
        id,
        "attest_" + sha(JSON.stringify([name, sql])).slice(0, 48),
      );
      return db.prepare(sql);
    });
  for (const row of db.prepare("SELECT * FROM review_requirement").all()) {
    const args = [
      row.case_id,
      1,
      row.finding,
      row.version,
      row.digest,
      "a".repeat(64),
    ];
    const [own, other] =
      row.finding === plan.partition
        ? [plan.include, plan.except]
        : [plan.except, plan.include];
    const [write, read] = commands(own),
      [denied, hidden] = commands(other);
    assert.equal(write.run(...args).changes, 0);
    db.prepare("INSERT INTO review_support VALUES(?,?,?,?,?)").run(
      ...args.slice(0, 3),
      args[5],
      "ok",
    );
    assert.equal(denied.run(...args).changes, 0);
    assert.equal(write.run(...args.with(3, 2)).changes, 0);
    assert.equal(write.run(...args.with(5, "b".repeat(64))).changes, 0);
    assert.equal(write.run(...args).changes, 1);
    assert.equal(write.run(...args).changes, 0);
    assert.deepEqual(Object.values(read.get(...args)), args);
    assert.equal(hidden.get(...args), undefined);
    db.exec("DELETE FROM review_support");
    assert.equal(read.get(...args), undefined);
  }
});
test("warehouse inspection restricts hazardous goods to a separate inspector", (t) => {
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  const inputs = {
    sku: "text",
    revision: "integer",
    class: "text",
    version: "integer",
    hash: "text",
    proof: "text",
  };
  const parameters = Object.keys(inputs).map((k) => [k, k]);
  const cap = {
    kind: "fastgentic.sor@1",
    config: {
      schema_version: 1,
      entities: { audit: { fields: inputs } },
      inputs,
      statements: ["write", "read"].map((mode) => ({
        mode,
        entity: "audit",
        columns: mode === "read" ? Object.keys(inputs) : [],
        parameters,
      })),
    },
  };
  const plan = {
    include: "expert",
    except: "general",
    partition: "hazard",
    parent: "stock",
    requirement: "checks",
    storedRevision: "stock_revision",
  };
  const records = { general: cap, expert: cap };
  const compiled = attestations(records, plan);
  assert.throws(() => attestations(records, { ...plan, partition: "' OR 1" }));
  db.exec(
    "CREATE TABLE stock(sku,revision);CREATE TABLE checks(sku,class,version,hash); CREATE TABLE audit(sku,stock_revision,class,version,hash,proof); INSERT INTO stock VALUES('item',2);INSERT INTO checks VALUES('item','hazard',1,'hash')",
  );
  const args = ["item", 2, "hazard", 1, "hash", "a".repeat(64)];
  for (const name of ["general", "expert"])
    assert.equal(
      db.prepare(compiled.get(name)[0].sql).run(...args).changes,
      Number(name === "expert"),
    );
});
