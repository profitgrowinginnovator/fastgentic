// Materialize a partitioned review against an exact source revision.
// Neither reviewer can choose its partition or attest a different digest.
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

export function attestations(records, plan) {
  assert.deepEqual(Object.keys(plan).sort(), [
    "except",
    "include",
    "parent",
    "partition",
    "requirement",
    "storedRevision",
  ]);
  const { parent, requirement, storedRevision, partition, include, except } =
    plan;
  assert.notEqual(include, except);
  const result = new Map();
  let shape;
  for (const name of [include, except]) {
    assert(Object.hasOwn(records, name));
    const cap = records[name];
    assert.equal(cap.kind, "fastgentic.sor@1");
    const { schema_version, entities, inputs, statements } = cap.config;
    assert.equal(schema_version, 1);
    assert.equal(statements.length, 2);
    const [write, read] = statements;
    assert.equal(write.mode, "write");
    assert.equal(read.mode, "read");
    assert.deepEqual(write.columns, []);
    const target = write.entity;
    assert.equal(read.entity, target);
    const columns = read.columns;
    assert.equal(columns.length, 6);
    const [scope, revision, category, version, digest, proof] = columns;
    for (const field of [
      name,
      parent,
      requirement,
      target,
      storedRevision,
      partition,
      ...columns,
    ])
      assert.match(field, /^[a-z][a-z0-9_]{0,62}$/);
    assert.equal(new Set([...columns, storedRevision]).size, 7);
    assert.deepEqual(inputs, {
      [scope]: "text",
      [revision]: "integer",
      [category]: "text",
      [version]: "integer",
      [digest]: "text",
      [proof]: "text",
    });
    assert.deepEqual(entities[target].fields, inputs);
    shape ??= [target, columns];
    assert.deepEqual([target, columns], shape);
    assert.deepEqual(
      write.parameters,
      columns.map((k) => [k, k]),
    );
    assert.deepEqual(read.parameters, write.parameters);
    const test = (name === include ? "=" : "<>") + "'" + partition + "'";
    const append = `INSERT INTO ${target}(${scope},${storedRevision},${category},${version},${digest},${proof})
SELECT o.${scope},o.${revision},r.${category},r.${version},r.${digest},?6 FROM ${parent} o JOIN ${requirement} r USING(${scope})
WHERE o.${scope}=?1 AND o.${revision}=?2 AND r.${category}=?3 AND r.${category}${test} AND r.${version}=?4 AND r.${digest}=?5 AND length(?6)=64 AND ?6 NOT GLOB '*[^0-9a-f]*'
ON CONFLICT DO NOTHING
`;
    const receipt = `SELECT ${scope},${storedRevision} AS ${revision},${category},${version},${digest},${proof} FROM ${target}
WHERE ${scope}=?1 AND ${storedRevision}=?2 AND ${category}=?3 AND ${category}${test} AND ${version}=?4 AND ${digest}=?5 AND ${proof}=?6
`;
    result.set(
      name,
      [append, receipt].map((sql) => ({
        id:
          "attest_" +
          createHash("sha256")
            .update(JSON.stringify([name, sql]))
            .digest("hex")
            .slice(0, 48),
        sql,
      })),
    );
  }
  return result;
}

export function installAttestations(directory, records, plan) {
  const generated = attestations(records, plan);
  for (const [name, pair] of generated)
    for (const [i, { id }] of pair.entries()) {
      assert.equal(records[name].config.statements[i].id, id);
      assert(records[name].permissions.includes("sql:" + id));
    }
  for (const pair of generated.values())
    for (const { id, sql } of pair)
      writeFileSync(join(directory, id + ".sql"), sql, {
        flag: "wx",
        mode: 0o600,
      });
  return generated;
}
