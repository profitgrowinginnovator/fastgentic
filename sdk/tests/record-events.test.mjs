import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { compileEvent, installEvents } from "./record-events.mjs";
import { receiptId } from "./record-receipts.mjs";

function reservation(t) {
  const dir = mkdtempSync(join(tmpdir(), "stock-event-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const filter = { field: "operation", equals: "reserved", at: 2 };
  const inputs = { sku: "text", version: "integer", proof: "text" };
  const parameters = Object.keys(inputs).map((k) => [k, k]);
  const plan = {
    source: "stock",
    where: ["status", "available"],
    conditions: [
      ["inspection", true, ["passed", 1]],
      ["recall", false, ["closed", null]],
    ],
  };
  const read = receiptId("reserve", filter);
  const cap = {
    kind: "fastgentic.sor@1",
    permissions: ["sql:" + read],
    config: {
      schema_version: 1,
      entities: { history: { fields: { ...inputs, operation: "text" } } },
      inputs,
      statements: [
        { entity: "history", mode: "write", columns: [], parameters },
        {
          entity: "history",
          mode: "read",
          id: read,
          columns: ["sku", "version", "operation", "proof"],
          parameters,
        },
      ],
    },
  };
  const { id } = compileEvent("reserve", cap, filter, plan);
  cap.config.statements[0].id = id;
  cap.permissions.push("sql:" + id);
  return {
    dir,
    cap,
    plan,
    install: () =>
      installEvents(
        dir,
        { reserve: cap },
        { reserve: filter },
        { reserve: plan },
      ),
  };
}
test("append requires same stock revision, valid proof and no outstanding recall", (t) => {
  const { install } = reservation(t);
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  db.exec(`CREATE TABLE stock(sku,version,status);
 CREATE TABLE inspection(sku,version,passed);
 CREATE TABLE recall(sku,version,closed);
 CREATE TABLE history(sku,version,operation,proof,PRIMARY KEY(sku,version,operation));
 INSERT INTO stock VALUES('a',2,'available'),('b',2,'closed');
 INSERT INTO inspection VALUES('a',1,1),('b',2,1);`);
  const write = db.prepare(install().get("reserve").sql);
  const proof = "a".repeat(64);
  assert.equal(write.run("a", 2, proof).changes, 0);
  assert.equal(write.run("b", 2, proof).changes, 0);
  db.exec(
    "INSERT INTO inspection VALUES('a',2,1); INSERT INTO recall VALUES('a',2,NULL)",
  );
  assert.equal(write.run("a", 2, proof).changes, 0);
  db.exec("UPDATE recall SET closed=1");
  for (const bad of ["", "a".repeat(63), "z".repeat(64)])
    assert.equal(write.run("a", 2, bad).changes, 0);
  assert.equal(write.run("a", 2, proof).changes, 1);
  assert.equal(write.run("a", 2, "b".repeat(64)).changes, 0);
  assert.equal(db.prepare("SELECT proof FROM history").get().proof, proof);
});
test("reject changed or malformed conditions and missing signed permissions before writing", (t) => {
  for (const change of [
    ({ plan }) => plan.conditions.pop(),
    ({ plan }) => (plan.conditions[0][1] = false),
    ({ plan }) => (plan.conditions[0][2][0] = "a OR 1"),
    ({ plan }) => (plan.where[1] = "'"),
    ({ plan }) => (plan.source = "other"),
    ({ cap }) => cap.permissions.pop(),
    ({ cap }) => cap.config.statements[0].parameters.reverse(),
  ]) {
    const fixture = reservation(t);
    change(fixture);
    assert.throws(fixture.install);
    assert.deepEqual(readdirSync(fixture.dir), []);
  }
});
