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
const src = new URL("../conveyancing/coordinator/", import.meta.url),
  portal = new URL("../conveyancing/portal/", import.meta.url);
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
    readFileSync(new URL("exchange-ready.sql", portal)),
  );
  installLegalLeases(stage, defs);
  db.exec(`
 CREATE TABLE active_deal(case_id,revision,price_pence);
 CREATE TABLE settlement(case_id,revision);
 CREATE TABLE completion_calendar(case_id,revision,due_day);
 CREATE TABLE shared_fact(case_id,revision,kind,evidence,PRIMARY KEY(case_id,revision,kind));
 CREATE TABLE participant(case_id);
 CREATE TABLE public_case_revision(case_id,sequence);
 CREATE TABLE completion_event(case_id,revision,event,evidence,PRIMARY KEY(case_id,revision,event));
 CREATE TABLE offer(case_id,revision,status);`);
  db.exec(readFileSync(join(stage, "schema.sql"), "utf8"));
  db.exec(
    "INSERT INTO active_deal VALUES('case',2,100); INSERT INTO participant VALUES('case'),('case'); INSERT INTO settlement VALUES('case',2); INSERT INTO completion_calendar VALUES('case',2,32);",
  );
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
  const exchange = () =>
    db
      .prepare(readFileSync(new URL("exchange-set.sql", portal), "utf8"))
      .run({ 1: "case", 2: 2, 3: digest }).changes;
  assert.equal(exchange(), 0);
  legal("buyer", "set", now - 1);
  assert.equal(legal("buyer", "get", now - 1), undefined);
  for (const role of ["buyer", "seller"]) {
    legal(role, "set", now + 60000);
    assert.equal(legal(role, "get", now + 60000).kind, role + "_legal");
    if (role === "buyer") assert.equal(exchange(), 0);
  }
  assert.equal(exchange(), 1);
  db.exec(
    "DELETE FROM completion_event; UPDATE legal_lease SET expires=0 WHERE kind='seller_legal'",
  );
  assert.equal(exchange(), 0);
  legal("seller", "set", now + 65000);
  assert.equal(exchange(), 1);
  console.log(
    "Coordinator SQL denied missing, unilateral and expired authority; two current leases permitted exchange and the expired side could renew.",
  );
} finally {
  db.close();
  rmSync(stage, { recursive: true, force: true });
}
