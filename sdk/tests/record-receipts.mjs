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
  if (Object.hasOwn(filter, "constants")) {
    assert.deepEqual(Object.keys(filter).sort(), ["constants", "next"]);
    assert.ok(
      filter.constants &&
        typeof filter.constants === "object" &&
        !Array.isArray(filter.constants),
    );
    const constants = Object.entries(filter.constants).sort(([a], [b]) =>
      a < b ? -1 : a > b ? 1 : 0,
    );
    for (const [field, value] of constants) {
      assert.match(field, identifier);
      if (typeof value === "string")
        assert.match(value, /^[a-z][a-z0-9_-]{0,62}$/);
      else assert.ok(Number.isSafeInteger(value));
    }
    if (filter.next !== null) assert.match(filter.next, identifier);
    return (
      "view_" +
      createHash("sha256")
        .update(JSON.stringify([name, constants, filter.next]))
        .digest("hex")
        .slice(0, 48)
    );
  }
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
      if (
        !id.startsWith("exact_") &&
        !id.startsWith("fixed_") &&
        !id.startsWith("view_")
      )
        continue;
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
      const projection = filter && Object.hasOwn(filter, "constants");
      const fields = config.entities[entity].fields;
      for (const field of columns) {
        assert.match(field, identifier);
        assert.ok(Object.hasOwn(fields, field));
      }
      const bound = projection
        ? columns.filter((f) => Object.hasOwn(config.inputs, f))
        : columns.filter((f) => f !== filter?.field);
      if (projection) {
        assert.deepEqual([...bound].sort(), Object.keys(config.inputs).sort());
        for (const [field, value] of Object.entries(filter.constants)) {
          assert.ok(columns.includes(field) && !bound.includes(field));
          assert.equal(
            fields[field],
            typeof value === "number" ? "integer" : "text",
          );
        }
        if (filter.next !== null)
          assert.ok(
            bound.includes(filter.next) && fields[filter.next] === "integer",
          );
      }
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
      const conditions = [];
      for (const field of columns) {
        const index = bound.indexOf(field);
        if (index >= 0)
          conditions.push(
            field +
              "=?" +
              (index + 1) +
              (projection && field === filter.next ? "+1" : ""),
          );
        else if (projection && Object.hasOwn(filter.constants, field)) {
          const value = filter.constants[field];
          conditions.push(
            field +
              "=" +
              (typeof value === "number" ? value : "'" + value + "'"),
          );
        }
      }
      if (filter && !projection) {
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
