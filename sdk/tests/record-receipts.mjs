// Offline compatibility fixture only. Materialize exact reads from the same
// SoR plan and grants that the fixture compiler signs. No SQL fragments,
// free-form values, joins or alternate projections are accepted from the caller.
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const identifier = /^[a-z][a-z0-9_]{0,62}$/;
export function receiptId(name, filter) {
  assert.match(name, identifier);
  if (filter === undefined) return "exact_" + name;
  assert.deepEqual(Object.keys(filter).sort(), ["at", "equals", "field"]);
  const { field, equals, at } = filter;
  assert.match(field, identifier);
  assert.match(equals, identifier);
  assert.ok(Number.isSafeInteger(at) && at >= 0);
  return (
    "fixed_" +
    createHash("sha256")
      .update(JSON.stringify([name, field, equals, at]))
      .digest("hex")
      .slice(0, 48)
  );
}

export function installReceipts(directory, capabilities, filters = {}) {
  const unused = new Set(Object.keys(filters));
  const receipts = new Map();
  for (const [name, capability] of Object.entries(capabilities)) {
    const { config, permissions } = capability;
    for (const statement of config.statements ?? []) {
      const { id, entity, columns, parameters } = statement;
      if (!id.startsWith("exact_") && !id.startsWith("fixed_")) continue;
      const filter = Object.hasOwn(filters, name) ? filters[name] : undefined;
      if (filter) assert.ok(unused.delete(name));
      assert.equal(capability.kind, "fastgentic.sor@1");
      assert.equal(config.schema_version, 1);
      assert.equal(id, receiptId(name, filter));
      assert.match(id, identifier);
      assert.ok(permissions.includes("sql:" + id));
      assert.equal(statement.mode, "read");
      assert.match(entity, identifier);
      assert.ok(Object.hasOwn(config.entities, entity));
      assert.ok(
        Array.isArray(columns) && columns.length && columns.length <= 64,
      );
      assert.equal(new Set(columns).size, columns.length);
      const bound = columns.filter((f) => f !== filter?.field);
      assert.ok(bound.length);
      assert.deepEqual(
        parameters,
        bound.map((field) => [field, field]),
      );
      for (const field of bound) {
        assert.match(field, identifier);
        assert.ok(Object.hasOwn(config.inputs, field));
        assert.equal(
          config.entities[entity].fields[field],
          config.inputs[field],
        );
      }
      assert.ok(!receipts.has(id));
      const conditions = bound.map((field, i) => field + "=?" + (i + 1));
      if (filter) {
        assert.equal(config.entities[entity].fields[filter.field], "text");
        assert.ok(!Object.hasOwn(config.inputs, filter.field));
        assert.ok(filter.at <= conditions.length);
        conditions.splice(
          filter.at,
          0,
          filter.field + "='" + filter.equals + "'",
        );
      }
      const where = conditions.join(" AND ");
      receipts.set(
        id,
        "SELECT " +
          columns.join(",") +
          " FROM " +
          entity +
          " WHERE " +
          where +
          "\n",
      );
    }
  }
  assert.equal(unused.size, 0);
  for (const [id, source] of receipts)
    writeFileSync(join(directory, id + ".sql"), source, {
      flag: "wx",
      mode: 0o600,
    });
  return receipts;
}
