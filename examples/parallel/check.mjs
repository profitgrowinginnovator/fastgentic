// Non-domain conformance check. Complete the second child before the first.
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { write } from "../travel/runtime.mjs";
import { deployFirm, host } from "../house-buying/deploy.mjs";
process.umask(0o077);
const temp = mkdtempSync(join(tmpdir(), "fg-join-")),
  source = join(temp, "spec"),
  dir = join(temp, "site"),
  tenant = "warehouse";
try {
  mkdirSync(source);
  mkdirSync(join(source, "statements"));
  writeFileSync(join(source, "schema.sql"), "PRAGMA user_version=1;");
  write(join(source, "records.json"), { capabilities: {} });
  const names = ["stock", "pack"];
  const caps = Object.fromEntries(
    names.map((name) => [
      name,
      {
        kind: "fastgentic.flow@1",
        permissions: [],
        config: {
          fields: { quantity: "integer", total: "integer" },
          inputs: ["quantity"],
          steps: [
            { op: "add", into: "total", left: "quantity", right: "quantity" },
          ],
          outputs: { total: "total" },
        },
      },
    ]),
  );
  const scopes = names.flatMap((n) => ["delegate:" + n, "invoke:" + n]).sort();
  caps.inspection = {
    kind: "fastgentic.parallel@1",
    permissions: scopes,
    config: {
      branches: names.map((name) => ({
        name,
        target: name,
        contract: "warehouse." + name + "@1",
        scopes: [],
        inputs: { quantity: "quantity" },
      })),
      timeout_ms: 180000,
    },
  };
  write(join(source, "application.json"), {
    $include: ["records.json"],
    schema_version: "1.0",
    application_id: "warehouse",
    version: "1.0.0",
    exports: { inspection: { protocols: [] } },
    capabilities: caps,
  });
  const identities = {
    operator: {
      actor: "inspector",
      tenant,
      scopes: ["invoke:inspection", "cancel:inspection", ...scopes],
    },
    limited: {
      actor: "trainee",
      tenant,
      scopes: ["invoke:inspection", "delegate:stock", "invoke:stock"],
    },
    store: {
      actor: "store",
      tenant,
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  await deployFirm(dir, source, tenant, identities);
  const start = (actor, input) =>
    host(dir, "run", actor, "inspection", "warehouse.inspection@1", input);
  const resume = (id) => host(dir, "resume", "operator", id);
  const invalid = await start("operator", {});
  const db = new DatabaseSync(join(dir, "state/executions.sqlite"), {
    readOnly: true,
  });
  try {
    const children = (id) =>
      db
        .prepare(
          "SELECT id,route FROM (SELECT id,json_extract(record,'$.route') AS route,parent FROM executions) WHERE parent=? ORDER BY route",
        )
        .all(id);
    assert.equal(invalid.status, "failed");
    assert.equal(children(invalid.execution).length, 0);
    const first = await start("operator", { quantity: 3 });
    assert.equal(first.status, "waiting", JSON.stringify(first));
    const branches = children(first.execution);
    assert.deepEqual(
      branches.map((b) => b.route),
      ["pack", "stock"],
    );
    for (const b of branches) {
      let result = await resume(b.id);
      for (let i = 0; i < 8 && result.status === "runnable"; i++)
        result = await resume(b.id);
      assert.equal(result.status, "completed", JSON.stringify(result));
    }
    let joined = await resume(first.execution);
    for (let i = 0; i < 8 && joined.status === "runnable"; i++)
      joined = await resume(first.execution);
    assert.equal(joined.status, "completed", JSON.stringify(joined));
    assert.deepEqual(JSON.parse(joined.output_json), {
      results: { pack: { total: 6 }, stock: { total: 6 } },
    });
    const other = await start("operator", { quantity: 1 });
    const stop = await host(
      dir,
      "cancel",
      "operator",
      other.execution,
      String(other.revision),
    );
    assert.equal(stop.status, "cancelled");
    assert.equal(
      db
        .prepare(
          "SELECT count(*) AS n FROM executions WHERE parent=? AND status='Cancelled'",
        )
        .get(other.execution).n,
      2,
    );
    console.log(
      "Durable join",
      first.execution,
      "children",
      branches,
      "cancelled tree",
      other.execution,
    );
  } finally {
    db.close();
  }
} finally {
  rmSync(temp, { recursive: true, force: true });
}
