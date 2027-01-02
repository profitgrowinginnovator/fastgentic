// Offline fixture compiler for transitions backed by versioned attachments.
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { receiptId } from "./record-receipts.mjs";

const identifier = /^[a-z][a-z0-9_]{0,62}$/;

export function transition(name, cap, filter, binding, rule) {
  assert.equal(cap.kind, "fastgentic.sor@1");
  const { schema_version, inputs, entities, statements } = cap.config;
  assert.equal(schema_version, 1);
  assert.equal(statements.length, 2);
  const [write, read] = statements;
  assert.equal(write.mode, "write");
  assert.deepEqual(write.columns, []);
  assert.equal(read.mode, "read");
  assert.equal(read.id, receiptId(name, filter));
  assert(cap.permissions.includes("sql:" + read.id));
  const [scope, subject, revision, state, proof, note] = read.columns;
  assert.equal(new Set(read.columns).size, 6);
  assert.equal(read.columns.length, 6);
  assert.equal(filter.next, revision);
  assert.deepEqual(Object.keys(filter.constants), [state]);
  const next = filter.constants[state];
  const target = write.entity;
  assert.deepEqual(Object.keys(binding).sort(), [
    "digest",
    "document",
    "table",
    "version",
  ]);
  const { table, digest, document, version } = binding;
  assert.equal(new Set([scope, digest, document, version]).size, 4);
  assert.deepEqual(Object.keys(rule).sort(), ["attachment", "from"]);
  const { from, attachment } = rule;
  for (const field of [
    ...read.columns,
    target,
    read.entity,
    table,
    digest,
    document,
    version,
    next,
    from,
  ])
    assert.match(field, identifier);
  assert.notEqual(next, from);
  assert(["latest", "current"].includes(attachment));
  assert.deepEqual(inputs, {
    [scope]: "text",
    [subject]: "text",
    [revision]: "integer",
    [proof]: "text",
    [note]: "text",
  });
  for (const entity of [target, read.entity])
    assert.deepEqual(entities[entity].fields, { ...inputs, [state]: "text" });
  assert.deepEqual(
    write.parameters,
    [scope, subject, revision, proof, note].map((key) => [key, key]),
  );
  assert.deepEqual(read.parameters, write.parameters);
  const evidence =
    attachment === "latest"
      ? ` AND ${version}=(SELECT max(${version}) FROM ${table} WHERE ${scope}=?1 AND ${document}=?2))`
      : `) AND ${proof}=?4`;
  const sql = `UPDATE ${target} SET ${revision}=${revision}+1,${state}='${next}',${proof}=?4,${note}=?5
WHERE ${scope}=?1 AND ${subject}=?2 AND ${revision}=?3 AND ${state}='${from}' AND length(trim(?5)) BETWEEN 1 AND 512
 AND EXISTS(SELECT 1 FROM ${table} WHERE ${scope}=?1 AND ${digest}=?4 AND ${document}=?2${evidence}
`;
  const id =
    "change_" +
    createHash("sha256")
      .update(JSON.stringify([name, sql]))
      .digest("hex")
      .slice(0, 48);
  return { id, sql };
}
export function installTransitions(directory, records, filters, plan) {
  assert.deepEqual(Object.keys(plan).sort(), ["binding", "rules"]);
  const changes = new Map();
  for (const [name, rule] of Object.entries(plan.rules)) {
    assert(Object.hasOwn(records, name) && Object.hasOwn(filters, name));
    const cap = records[name];
    const { id, sql } = transition(
      name,
      cap,
      filters[name],
      plan.binding,
      rule,
    );
    assert.equal(cap.config.statements[0].id, id);
    assert(cap.permissions.includes("sql:" + id));
    changes.set(name, { id, sql });
  }
  for (const [name, cap] of Object.entries(records))
    for (const stmt of cap.config.statements ?? [])
      if (stmt.id.startsWith("change_"))
        assert.equal(changes.get(name)?.id, stmt.id);
  for (const { id, sql } of changes.values())
    writeFileSync(join(directory, id + ".sql"), sql, {
      flag: "wx",
      mode: 0o600,
    });
  return changes;
}
