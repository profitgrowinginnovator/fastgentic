// Offline synthetic fixture compiler. Bind a digest-backed append and its
// correlated prerequisites to the permission of the signed transaction.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { receiptId } from "./record-receipts.mjs";

const identifier = /^[a-z][a-z0-9_]{0,62}$/;
function predicate(alias, pair) {
  assert(Array.isArray(pair) && pair.length === 2);
  const [key, value] = pair;
  assert.match(key, identifier);
  const field = alias + "." + key;
  if (value === null) return field + " IS NULL";
  if (typeof value === "number") {
    assert(Number.isSafeInteger(value));
    return field + "=" + value;
  }
  assert.match(value, identifier);
  return field + "='" + value + "'";
}

export function compileEvent(name, cap, filter, plan) {
  assert.match(name, identifier);
  assert.equal(cap.kind, "fastgentic.sor@1");
  assert.equal(cap.config.schema_version, 1);
  assert.deepEqual(Object.keys(plan).sort(), ["conditions", "source", "where"]);
  const { source, where, conditions } = plan;
  assert.match(source, identifier);
  assert(
    Array.isArray(conditions) &&
      conditions.length > 0 &&
      conditions.length <= 16,
  );
  const { statements, inputs, entities } = cap.config;
  assert.equal(statements.length, 2);
  const [write, read] = statements;
  assert.equal(write.mode, "write");
  assert.equal(read.mode, "read");
  assert.deepEqual(write.columns, []);
  const target = write.entity;
  assert.match(target, identifier);
  assert.equal(read.entity, target);
  assert.equal(filter.at, 2);
  assert.equal(read.id, receiptId(name, filter));
  assert(cap.permissions.includes("sql:" + read.id));
  const [key, revision, kind, digest] = read.columns;
  assert.equal(read.columns.length, 4);
  for (const id of read.columns) assert.match(id, identifier);
  assert.equal(new Set(read.columns).size, 4);
  assert.equal(filter.field, kind);
  assert.deepEqual(inputs, {
    [key]: "text",
    [revision]: "integer",
    [digest]: "text",
  });
  assert.deepEqual(entities[target].fields, { ...inputs, [kind]: "text" });
  assert.deepEqual(
    write.parameters,
    [key, revision, digest].map((k) => [k, k]),
  );
  assert.deepEqual(read.parameters, write.parameters);
  const constraints = [
    ...(where === null ? [] : [predicate("d", where)]),
    "d." + key + "=?1",
    "d." + revision + "=?2",
    "length(?3)=64",
    "?3 NOT GLOB '*[^0-9a-f]*'",
  ];
  for (const condition of conditions) {
    assert(Array.isArray(condition) && condition.length === 3);
    const [table, present, match] = condition;
    assert.match(table, identifier);
    assert.equal(typeof present, "boolean");
    const tests = [key, revision].map((field) => "x." + field + "=d." + field);
    if (match !== null) tests.push(predicate("x", match));
    constraints.push(
      (present ? "" : "NOT ") +
        "EXISTS(SELECT 1 FROM " +
        table +
        " x WHERE " +
        tests.join(" AND ") +
        ")",
    );
  }
  const sql = `INSERT INTO ${target}(${read.columns.join(",")}) SELECT d.${key},d.${revision},'${filter.equals}',?3 FROM ${source} d WHERE ${constraints.join(" AND ")}
ON CONFLICT DO NOTHING
`;
  const id =
    "append_" +
    createHash("sha256")
      .update(JSON.stringify([name, sql]))
      .digest("hex")
      .slice(0, 48);
  return { id, sql };
}

export function installEvents(directory, records, filters, plans) {
  const operations = new Map();
  for (const [name, plan] of Object.entries(plans)) {
    assert(Object.hasOwn(records, name) && Object.hasOwn(filters, name));
    const cap = records[name];
    const { id, sql } = compileEvent(name, cap, filters[name], plan);
    assert.equal(cap.config.statements[0].id, id);
    assert(cap.permissions.includes("sql:" + id));
    operations.set(name, { id, sql });
  }
  for (const [name, cap] of Object.entries(records))
    for (const stmt of cap.config.statements ?? [])
      if (stmt.id.startsWith("append_"))
        assert.equal(operations.get(name)?.id, stmt.id);
  for (const { id, sql } of operations.values())
    writeFileSync(join(directory, id + ".sql"), sql, {
      flag: "wx",
      mode: 0o600,
    });
  return operations;
}
