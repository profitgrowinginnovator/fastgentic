import plans from "../../../../sdk/tests/house-record-plan.cjs";
import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const read = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
const db = new DatabaseSync(":memory:");
db.exec("PRAGMA foreign_keys=ON");
for (const p of [
  "../../coordinator/schema",
  "../../portfolio/membership",
  "grants",
])
  db.exec(read(p));
db.exec(`INSERT INTO sale VALUES ('sale','Test','Address',100);
INSERT INTO matter_assignment(tenant,actor,case_id) VALUES ('firm','reviewer','sale'),('firm','other','sale');
INSERT INTO research_grant VALUES ('firm','reviewer','sale',1);
INSERT INTO research_source VALUES ('firm','reviewer','sale',1,'agreement',3,lower(hex(zeroblob(32))));`);
const config = JSON.parse(read("application.json"));
const access = db.prepare(read("statements/research_access"));
const check = db.prepare(read("statements/research_check"));
for (const [name, stmt] of [
  ["research_access", access],
  ["research_check", check],
]) {
  assert.deepEqual(
    stmt.columns().map((c) => c.name),
    config.capabilities[name].config.statements[0].columns,
  );
}
const identity = ["firm", "reviewer", "sale"];
function denied(params) {
  assert.equal(access.get(...params).research_task, "");
  assert.equal(check.get(...params, 1).eligible, 0);
}
const offer = JSON.parse(access.get(...identity).research_task);
assert.equal(offer.revision, 1);
assert.equal(offer.case_id, "sale");
assert.equal(check.get(...identity, 1).eligible, 1);
assert.equal(check.get(...identity, 2).eligible, 0);
for (const [i, value] of ["another", "other", "different"].entries())
  denied(identity.with(i, value));
for (const mutation of [
  "DELETE FROM research_source",
  "UPDATE research_source SET revision=2",
  "DELETE FROM research_grant",
  "DELETE FROM matter_assignment",
  "INSERT INTO offer(case_id,revision,price_pence,status) VALUES ('sale',2,120,'proposed')",
  "INSERT INTO completion_event VALUES('sale',1,'exchanged',lower(hex(zeroblob(32))))",
  "INSERT INTO completion_event VALUES('sale',1,'withdrawn',lower(hex(zeroblob(32))))",
]) {
  db.exec("SAVEPOINT prior");
  db.exec(mutation);
  denied(identity);
  db.exec("ROLLBACK TO prior; RELEASE prior");
}
assert.deepEqual(JSON.parse(check.get(...identity, 1).sources), {
  agreement: { version: 3, sha256: "0".repeat(64) },
});
assert(!("collection" in config.exports));
assert(!("draft" in config.exports));
assert(!("research_check" in config.exports));
// Only the initial access check can checkpoint. Never persist a draft or
// an authorization decision between generation and disclosure.
const steps = config.capabilities.research.config.steps;
assert.equal(steps.length, 2);
assert.equal(steps[0].target, "research_check");
const final = steps[1];
assert.equal(final.yes.length, 2);
assert.equal(final.yes[0].target, "research_check");
for (const gate of [final, final.yes[1]]) {
  assert.equal(gate.op, "branch");
  assert.equal(gate.field, "eligible");
  assert.equal(gate.equals, true);
  assert.equal(gate.no.at(-1).op, "reject");
}
assert.deepEqual(final.yes[1].yes.map((call) => call.target), ["draft"]);
assert.equal(config.capabilities.draft.config.resolver.target, "research_check");
db.close();
console.log(
  "Research access, revocation, pending offers, stale revision and closed matters passed",
);
