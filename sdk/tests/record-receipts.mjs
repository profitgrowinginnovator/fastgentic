// Offline compatibility fixture only. Materialize exact reads from the same
// SoR plan and grants that the fixture compiler signs. No SQL fragments,
// literals, joins or alternate projections are accepted from the caller.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const identifier = /^[a-z][a-z0-9_]{0,62}$/;
export function installReceipts(directory, capabilities) {
  const receipts = new Map();
  for (const [name, capability] of Object.entries(capabilities)) {
    const { config, permissions } = capability;
    for (const statement of config.statements ?? []) {
      const { id, entity, columns, parameters } = statement;
      if (!id.startsWith("exact_")) continue;
      assert.equal(capability.kind, "fastgentic.sor@1");
      assert.equal(config.schema_version, 1);
      assert.equal(id, "exact_" + name);
      assert.match(id, identifier);
      assert.ok(permissions.includes("sql:" + id));
      assert.equal(statement.mode, "read");
      assert.match(entity, identifier);
      assert.ok(Object.hasOwn(config.entities, entity));
      assert.ok(
        Array.isArray(columns) && columns.length && columns.length <= 64,
      );
      assert.equal(new Set(columns).size, columns.length);
      assert.deepEqual(
        parameters,
        columns.map((field) => [field, field]),
      );
      for (const field of columns) {
        assert.match(field, identifier);
        assert.ok(Object.hasOwn(config.inputs, field));
        assert.equal(
          config.entities[entity].fields[field],
          config.inputs[field],
        );
      }
      assert.ok(!receipts.has(id));
      const where = columns
        .map((field, i) => field + "=?" + (i + 1))
        .join(" AND ");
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
  for (const [id, source] of receipts)
    writeFileSync(join(directory, id + ".sql"), source, {
      flag: "wx",
      mode: 0o600,
    });
  return receipts;
}
