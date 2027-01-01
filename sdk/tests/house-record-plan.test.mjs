import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import plans from "./house-record-plan.cjs";

const root = new URL("../../examples/house-buying/", import.meta.url);
const read = (url) => readFileSync(url, "utf8");
const digest = (text) => createHash("sha256").update(text).digest("hex");
const normalize = (source) =>
  source
    .match(
      /--[^\n]*|'(?:[^']|'')*'|[a-zA-Z_]\w*|\?\d*|\d+|<>|>=|<=|\|\||[^\s]/g,
    )
    .filter((token) => !token.startsWith("--"))
    .map((token) => (token.startsWith("'") ? token : token.toLowerCase()))
    .join(" ")
    .replace(/ ;$/, "");

test("every record operation, provider permission and migration matches its reviewed source", () => {
  const rows = read(
    new URL("../../docs/evidence/pc17/record-plans.tsv", import.meta.url),
  )
    .trimEnd()
    .split("\n")
    .slice(1);
  const handled = new Set(),
    seen = new Set(),
    grants = new Set();
  for (const row of rows) {
    const [file, original, canonical, id] = row.split("\t");
    assert(!seen.has(file));
    seen.add(file);
    const [, dir, , name] = file.match(/^(.*?)(\/statements)?\/([^/]+)\.sql$/);
    const base = new URL(dir + "/", root);
    const compiled = plans.load(base);
    const op = compiled.operations.get(name);
    assert.equal(op?.id ?? name, id);
    const sql = op?.sql ?? compiled.migrations.get(name);
    assert.equal(digest(normalize(sql)), canonical, file);
    if (process.env.FASTGENTIC_PRIOR_RECORDS) {
      const prior = read(new URL(file, process.env.FASTGENTIC_PRIOR_RECORDS));
      assert.equal(digest(prior), original);
      assert.equal(normalize(prior), normalize(sql), file);
    }
    if (!handled.has(dir)) {
      handled.add(dir);
      for (const file of ["application.json", "records.json"]) {
        const app = new URL(file, base);
        if (!existsSync(app)) continue;
        for (const cap of Object.values(JSON.parse(read(app)).capabilities)) {
          for (const stmt of cap.config?.statements ?? []) {
            if (!stmt.id.startsWith("plan_")) continue;
            assert(cap.permissions.includes("sql:" + stmt.id));
            assert(
              [...compiled.operations.values()].some((o) => o.id === stmt.id),
              stmt.id,
            );
            grants.add(stmt.id);
          }
        }
      }
    }
  }
  assert.equal(seen.size, 90);
  assert.equal(handled.size, 10);
  assert.equal(grants.size, 69);
  const dynamic = plans
    .load(new URL("portal/", root))
    .operations.get("assigned_case_get");
  assert(!grants.has(dynamic.id));
  for (const dir of handled) {
    const spec = plans.load(new URL(dir + "/", root));
    for (const [name, { id }] of spec.operations) {
      assert(grants.has(id) || id === dynamic.id, name);
      assert(
        seen.has(
          dir + (id === dynamic.id ? "/" : "/statements/") + name + ".sql",
        ),
      );
    }
    for (const name of spec.migrations.keys())
      assert(seen.has(dir + "/" + name + ".sql"));
  }
});
test("unrelated scoped inventory enforces atomic reservation, partial uniqueness, and audit", (t) => {
  const db = new DatabaseSync(":memory:");
  t.after(() => db.close());
  const input = {
    version: 1,
    migrations: {
      inventory: [
        {
          table: "stock",
          fields: [
            { name: "tenant", type: "TEXT" },
            { name: "sku", type: "TEXT" },
            { name: "active", type: "INTEGER" },
          ],
          strict: true,
        },
        {
          index: "single_reservation",
          unique: true,
          on: "stock",
          columns: ["tenant", "sku"],
          where: ["=", { ref: "active" }, 1],
        },
        { table: "history", fields: [{ name: "sku", type: "TEXT" }] },
        {
          trigger: "record_change",
          timing: "after",
          event: "insert",
          on: "stock",
          actions: [{ insert: "history", values: [[{ ref: "NEW.sku" }]] }],
        },
      ],
    },
    operations: {
      reserve: {
        insert: "stock",
        values: [[{ param: 1 }, { param: 2 }, 1]],
        conflict: [],
      },
    },
  };
  const compiled = plans.compile(input);
  db.exec(compiled.migrations.get("inventory"));
  const insert = db.prepare(compiled.operations.get("reserve").sql);
  assert.equal(insert.run("one", "item").changes, 1);
  assert.equal(insert.run("one", "item").changes, 0);
  assert.equal(insert.run("two", "item").changes, 1);
  db.exec("BEGIN;UPDATE stock SET active=0;");
  assert.equal(insert.run("one", "item").changes, 1);
  db.exec("ROLLBACK");
  assert.equal(db.prepare("SELECT count(*) n FROM history").get().n, 2);
  for (const bad of [
    { insert: "stock;--" },
    { where: "1 OR 1" },
    { values: [[{ fn: "load_extension", args: [] }]] },
    { values: [[{ ref: "sku --" }]] },
    { values: [[{ param: 0 }]] },
    { values: [[{ literal: "ok", sql: "DROP" }]] },
  ]) {
    assert.throws(() =>
      plans.compile({
        ...input,
        operations: { reserve: { ...input.operations.reserve, ...bad } },
      }),
    );
  }
});

import { mkdtempSync, rmSync, appendFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { installFundingSources } from "../../examples/house-buying/portal/funding-source.mjs";
import { installLegalLeases } from "../../examples/federation/readiness-lease.mjs";

test("profile-specific operations bind grants to their final bytes", (t) => {
  for (const [dir, app, edit, routes] of [
    ["buyerfunding", "application", installFundingSources, ["confirm_source"]],
    [
      "coordinator",
      "records",
      installLegalLeases,
      ["buyer_legal", "seller_legal"],
    ],
  ]) {
    const stage = mkdtempSync(join(tmpdir(), "profile-plan-"));
    t.after(() => rmSync(stage, { recursive: true, force: true }));
    const source = new URL(dir + "/", root);
    const defs = JSON.parse(read(new URL(app + ".json", source)));
    const previous = structuredClone(defs);
    plans.stage(source, stage);
    if (dir === "coordinator")
      appendFileSync(
        join(stage, "schema.sql"),
        plans.lookup(root, "portal/exchange-ready"),
      );
    edit(stage, defs);
    for (const route of routes) {
      const cap = defs.capabilities[route];
      for (const [i, stmt] of cap.config.statements.entries()) {
        const suffix =
          dir === "coordinator" ? ["set", "get"] : ["apply", "receipt"];
        const old = previous.capabilities[route].config.statements[i].id;
        assert.notEqual(stmt.id, old);
        assert(!existsSync(join(stage, "statements", old + ".sql")));
        assert(!cap.permissions.includes("sql:" + old));
        assert(cap.permissions.includes("sql:" + stmt.id));
        const file = join(stage, "statements", stmt.id + ".sql");
        assert.equal(
          plans.operationId(route + "_" + suffix[i], read(file)),
          stmt.id,
        );
        appendFileSync(file, " ");
        assert.throws(() =>
          plans.specialize(
            stage,
            defs,
            route,
            i,
            route + "_" + suffix[i],
            (s) => s + " ",
          ),
        );
      }
    }
  }
});
