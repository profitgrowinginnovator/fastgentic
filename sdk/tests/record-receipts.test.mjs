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

test("a historical result binds the next version and fixed state", (t) => {
  const { directory, stock, statement } = inventory(t);
  const plan = { constants: { state: "received", location: 1 }, next: "units" };
  const fields = stock.config.entities.item.fields;
  stock.config.inputs = { ...fields };
  Object.assign(fields, {
    state: "text",
    location: "integer",
    summary: "text",
  });
  statement.columns.push("state", "location", "summary");
  statement.id = receiptId("stock", plan);
  stock.permissions = ["sql:" + statement.id];
  for (const altered of [
    { ...plan, next: null },
    { ...plan, constants: { state: "cancelled", location: 1 } },
    { ...plan, constants: { state: "received", location: 2 } },
  ]) {
    assert.throws(() =>
      installReceipts(directory, { stock }, { stock: altered }),
    );
  }
  const read = installReceipts(directory, { stock }, { stock: plan });
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  db.exec(
    "CREATE TABLE item(warehouse TEXT, sku TEXT, units INTEGER, state TEXT, location INTEGER, summary TEXT) STRICT; INSERT INTO item VALUES ('east','a',2,'received',1,'match'),('east','a',2,'cancelled',1,'wrong state'),('east','a',2,'received',2,'wrong site')",
  );
  const query = db.prepare(read.get(statement.id));
  assert.deepEqual(
    query.all("east", "a", 1).map((r) => r.summary),
    ["match"],
  );
  assert.equal(query.get("east", "a", 2), undefined);
});
