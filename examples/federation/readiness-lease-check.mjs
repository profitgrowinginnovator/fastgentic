// Exercise the production SQL statements with a synthetic clock-independent ledger.
import assert from "node:assert/strict";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import { installLegalLeases } from "./readiness-lease.mjs";
const src = new URL("../house-buying/coordinator/", import.meta.url),
  portal = new URL("../house-buying/portal/", import.meta.url);
const stage = mkdtempSync(join(tmpdir(), "fastgentic-readiness-lease-")),
  db = new DatabaseSync(":memory:");
try {
  mkdirSync(join(stage, "statements"));
  for (const role of ["buyer", "seller"])
    for (const end of ["set", "get"]) {
      const name = role + "_legal_" + end + ".sql";
      cpSync(
        new URL("statements/" + name, src),
        join(stage, "statements", name),
      );
    }
  const defs = JSON.parse(readFileSync(new URL("records.json", src)));
  writeFileSync(
    join(stage, "schema.sql"),
    readFileSync(new URL("schema.sql", src), "utf8") +
      readFileSync(new URL("exchange-ready.sql", portal), "utf8"),
  );
  installLegalLeases(stage, defs);
  db.exec(readFileSync(join(stage, "schema.sql"), "utf8"));
  db.exec(`
    CREATE TABLE public_case_revision(case_id TEXT PRIMARY KEY, sequence INTEGER);
    INSERT INTO public_case_revision VALUES('case',1);
    INSERT INTO sale VALUES('case','Title','Street',125);
    UPDATE offer SET status='superseded' WHERE case_id='case';
    INSERT INTO offer(case_id,revision,price_pence,status) VALUES('case',2,100,'accepted');
    INSERT INTO participant VALUES('case','buyer','alice','one','buy',31,35),
                                  ('case','seller','bob','two','sell',31,35);
    INSERT INTO settlement VALUES('case',2,0,100,0,0,0,100);
    INSERT INTO completion_calendar VALUES('case',2,32,0);
  `);
  const now = Date.now(),
    digest = "a".repeat(64);
  function legal(role, end, expiry) {
    const stmt = db.prepare(
      readFileSync(
        join(stage, "statements", role + "_legal_" + end + ".sql"),
        "utf8",
      ),
    );
    const args = { 1: "case", 2: 2, 3: digest, 4: expiry };
    return end === "set" ? stmt.run(args) : stmt.get(args);
  }
  const ready = () => db.prepare("SELECT count(*) AS n FROM exchange_ready WHERE case_id='case' AND revision=2").get().n;
  const exchange = () =>
    db
      .prepare(readFileSync(new URL("statements/exchange_set.sql", src), "utf8"))
      .run({ 1: "case", 2: 2, 3: digest }).changes;
  assert.equal(ready(), 0);
  assert.equal(exchange(), 0);
  legal("buyer", "set", now - 1);
  assert.equal(legal("buyer", "get", now - 1), undefined);
  for (const role of ["buyer", "seller"]) {
    legal(role, "set", now + 60000);
    assert.equal(legal(role, "get", now + 60000).kind, role + "_legal");
    if (role === "buyer") assert.equal(exchange(), 0);
  }
  assert.equal(ready(), 1);
  assert.equal(exchange(), 1);
  assert.equal(exchange(), 0);
  db.exec(
    "DELETE FROM completion_event; UPDATE legal_lease SET expires=0 WHERE kind='seller_legal'",
  );
  assert.equal(ready(), 0);
  assert.equal(exchange(), 0);
  legal("seller", "set", now + 65000);
  assert.equal(ready(), 1);
  assert.equal(exchange(), 1);
  assert.equal(exchange(), 0);
  console.log(
    "Coordinator SQL denied missing, unilateral and expired authority; two current leases permitted exchange and the expired side could renew.",
  );
} finally {
  db.close();
  rmSync(stage, { recursive: true, force: true });
}
