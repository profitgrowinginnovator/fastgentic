import assert from "node:assert/strict";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { receiptId } from "./record-receipts.mjs";
import { transition, installTransitions } from "./record-transitions.mjs";

test("warehouse checks bind the current inspection to a revision and the signed rule", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "inspection-"));
  const db = new DatabaseSync(":memory:");
  t.after(() => {
    db.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const inputs = {
    warehouse: "text",
    sku: "text",
    version: "integer",
    proof: "text",
    note: "text",
  };
  const fields = { ...inputs, state: "text" };
  const filter = { next: "version", constants: { state: "approved" } };
  const parameters = Object.keys(inputs).map((k) => [k, k]);
  const read = receiptId("approve", filter);
  const cap = {
    kind: "fastgentic.sor@1",
    permissions: ["sql:" + read],
    config: {
      schema_version: 1,
      inputs,
      entities: { stock: { fields }, audit: { fields } },
      statements: [
        { entity: "stock", mode: "write", columns: [], parameters },
        {
          entity: "audit",
          mode: "read",
          id: read,
          columns: ["warehouse", "sku", "version", "state", "proof", "note"],
          parameters,
        },
      ],
    },
  };
  const binding = {
    table: "inspection",
    digest: "hash",
    document: "part",
    version: "sequence",
  };
  const rule = { from: "waiting", attachment: "latest" };
  const { id } = transition("approve", cap, filter, binding, rule);
  cap.permissions.push("sql:" + id);
  cap.config.statements[0].id = id;
  const install = (r = rule, b = binding) =>
    installTransitions(
      dir,
      { approve: cap },
      { approve: filter },
      { binding: b, rules: { approve: r } },
    );
  assert.throws(() => install({ ...rule, attachment: "current" }));
  assert.throws(() => install({ ...rule, from: "rejected" }));
  assert.throws(() => install(rule, { ...binding, table: "x;--" }));
  assert.deepEqual(readdirSync(dir), []);
  db.exec(`CREATE TABLE stock(warehouse,sku,version,state,proof,note);
    CREATE TABLE inspection(warehouse,part,sequence,hash);
    INSERT INTO stock VALUES('east','valve',1,'waiting',NULL,NULL);
    INSERT INTO inspection VALUES('east','valve',1,'old'),('east','valve',2,'new'),('west','valve',3,'other');`);
  const update = db.prepare(install().get("approve").sql);
  for (const [hash, expected] of [
    ["old", 0],
    ["other", 0],
    ["new", 1],
    ["new", 0],
  ]) {
    const result = update.run("east", "valve", 1, hash, "verified");
    assert.equal(result.changes, expected);
  }
  assert.deepEqual(
    Object.values(db.prepare("SELECT version,state,proof FROM stock").get()),
    [2, "approved", "new"],
  );
});
