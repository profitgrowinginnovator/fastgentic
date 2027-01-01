import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { installReceipts, receiptId } from "./record-receipts.mjs";

function inventory(t) {
  const directory = mkdtempSync(join(tmpdir(), "receipt-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const fields = { warehouse: "text", sku: "text", units: "integer" };
  const statement = {
    id: "exact_stock",
    entity: "item",
    mode: "read",
    columns: Object.keys(fields),
    parameters: Object.keys(fields).map((field) => [field, field]),
  };
  const stock = {
    kind: "fastgentic.sor@1",
    permissions: ["sql:exact_stock"],
    config: {
      schema_version: 1,
      inputs: fields,
      entities: { item: { fields } },
      statements: [statement],
    },
  };
  return {
    directory,
    stock,
    statement,
    install: () => installReceipts(directory, { stock }),
  };
}
test("stock receipts require all fields and cannot replace an installed read", (t) => {
  const { install } = inventory(t);
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  db.exec(
    "CREATE TABLE item(warehouse TEXT,sku TEXT,units INTEGER) STRICT; INSERT INTO item VALUES ('east','a',3),('west','a',4)",
  );
  const read = db.prepare(install().get("exact_stock"));
  assert.equal(read.get("east", "a", 3).units, 3);
  assert.equal(read.get("west", "a", 3), undefined);
  assert.equal(read.get("east", "' OR 1=1 --", 3), undefined);
  assert.throws(install, /EEXIST/);
});
test("reject malformed, ungranted or ambiguous read plans before installation", (t) => {
  for (const change of [
    ({ stock }) => (stock.permissions = []),
    ({ statement }) => (statement.id = "exact_../unsafe"),
    ({ statement }) => (statement.mode = "write"),
    ({ statement }) => (statement.entity = "item; DELETE FROM item"),
    ({ statement }) => statement.parameters.reverse(),
    ({ statement }) => statement.columns.push("sku"),
    ({ stock, statement }) => stock.config.statements.push(statement),
  ]) {
    const fixture = inventory(t);
    change(fixture);
    assert.throws(fixture.install);
    assert.deepEqual(readdirSync(fixture.directory), []);
  }
});

test("a signed stock receipt binds the warehouse and disallows caller overrides", (t) => {
  const { directory, stock, statement } = inventory(t);
  const filter = { field: "warehouse", equals: "east", at: 0 };
  statement.id = receiptId("stock", filter);
  stock.permissions = ["sql:" + statement.id];
  stock.config.inputs = { sku: "text", units: "integer" };
  statement.parameters.shift();
  const install = (filters) => installReceipts(directory, { stock }, filters);
  for (const filters of [
    {},
    { stock: { ...filter, equals: "west" } },
    { stock: { ...filter, equals: "east' OR 1=1 --" } },
    { stock: { ...filter, at: 1 } },
    { stock: filter, extra: filter },
  ]) {
    assert.throws(() => install(filters));
    assert.deepEqual(readdirSync(directory), []);
  }
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  db.exec(
    "CREATE TABLE item(warehouse TEXT,sku TEXT,units INTEGER) STRICT; INSERT INTO item VALUES ('east','a',3),('west','a',3)",
  );
  const q = db.prepare(install({ stock: filter }).get(statement.id));
  assert.deepEqual(
    q.all("a", 3).map((r) => r.warehouse),
    ["east"],
  );
});
