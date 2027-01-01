import plans from "../../../sdk/tests/house-record-plan.cjs";
// Only this in-memory SQL test substitutes dummy proof and acknowledgment rows.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import guard from "../../../sdk/tests/house-guard.cjs";
const operations = guard(JSON.parse(readFileSync(new URL("guard.json", import.meta.url), "utf8")));
const decision = (step) => db.prepare(operations.find((op) => op.step === step).text);
const db = new DatabaseSync(":memory:");
const sql = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
for (const name of [
  "../coordinator/schema",
  "../portfolio/membership",
  "../portfolio/settlement-tasks",
  "../signing/assignments",
  "../signing/delivery/schema",
  "schema",
])
  db.exec(sql(name));
db.exec("INSERT INTO sale VALUES('CASE-01','Test','Street',62500000)");
const author = "buyer_conveyancer",
  peer = "seller_conveyancer",
  agent = "estate_agent";
for (const role of [author, peer, agent, "buyer", "seller"])
  db.prepare(
    "INSERT INTO matter_assignment(tenant,actor,case_id) VALUES('local',?,'CASE-01')",
  ).run(role);
let serial = 0;
const digest = () => (++serial).toString(16).padStart(64, "0");
for (const format of ["docx", "pmd"]) {
  const task = format + "-review-001",
    reviewed = digest();
  db.prepare(
    "INSERT INTO signature_assignment VALUES(?,'local','CASE-01',1,?,?,'test',?,?,?,?,0)",
  ).run(task, author, peer, format, digest(), reviewed, Date.now() + 60000);
  db.prepare("INSERT INTO revision_import VALUES(?,?,123)").run(task, reviewed);
  for (const role of [author, peer])
    db.prepare("INSERT INTO signature_receipt VALUES(?,?,'{}',?)").run(
      task,
      role,
      digest(),
    );
}
db.exec(readFileSync(new URL("../../../sdk/tests/fixtures/house-review/plan.sql",import.meta.url),"utf8"));
const rows = (name) => db.prepare("SELECT * FROM " + name).all();
const submit = (table, r) =>
  db
    .prepare("INSERT INTO " + table + "_decision VALUES(?,?,?,?,?,?)")
    .run(r.tenant, r.actor, r.case_id, r.revision, r.event, r.evidence);
function decide(actor, event, table = "clearance") {
  const r = rows(table + "_ready").find((r) => r.actor === actor);
  assert.equal(r?.event, event);
  for (const change of [
    { actor: "outsider" },
    { tenant: "other" },
    { revision: 2 },
    { evidence: digest() },
  ])
    assert.throws(() => submit(table, { ...r, ...change }));
  if (table === "clearance") {
    const task = db
      .prepare(sql("statements/clearance_tasks"))
      .get("local", actor, r.case_id);
    assert.equal(JSON.parse(task[event + "_task"]).evidence, r.evidence);
    const args = {
      1: r.tenant,
      2: actor,
      3: r.case_id,
      4: 1,
      5: event,
      6: r.evidence,
    };
    for (const [name, field] of [
      ["check", "eligible"],
      ["apply"],
      ["result", "recorded"],
    ]) {
      const stmt = decision(name);
      if (field) assert.equal(stmt.get(args)[field], 1);
      else assert.equal(stmt.run(args).changes, 1);
    }
  } else submit(table, r);
  assert.throws(() => submit(table, r));
}
for (const format of ["docx", "pmd"]) {
  assert.equal(rows("clearance_ready").length, 0);
  db.prepare("INSERT INTO delivery_receipt VALUES(?,'{}',?)").run(
    format + "-review-001",
    digest(),
  );
}
decide(peer, "respond");
decide(author, "clear");
decide("seller", "consent");
assert.equal(rows("matter_ready").length, 0);
assert.equal(rows("completion_calendar").length, 0);
decide("buyer", "consent");
let exchange = rows("matter_ready")[0];
for (const change of [
  "UPDATE signature_assignment SET revoked=1",
  "DELETE FROM matter_assignment WHERE actor='seller'",
  "INSERT INTO payment_hold VALUES('CASE-01',1,'check',NULL)",
  "UPDATE settlement SET lender=0",
  "INSERT INTO offer VALUES(2,'CASE-01',2,150,'proposed')",
  "UPDATE signature_assignment SET expires_ms=0",
]) {
  db.exec("SAVEPOINT bad");
  if (change.includes("expires_ms"))
    db.exec("DROP TRIGGER immutable_signature_assignment");
  db.exec(change);
  assert.equal(rows("clearance_context").length, 0);
  assert.throws(() => submit("matter", exchange));
  db.exec("ROLLBACK TO bad; RELEASE bad");
}
decide(author, "exchanged", "matter");
assert.equal(rows("matter_ready").length, 0);
decide(author, "funds");
decide(author, "completed", "matter");
assert.deepEqual(
  rows("matter_ready").map((r) => r.event),
  ["keys_released"],
);
decide(agent, "keys_released", "matter");
decide(author, "registered", "matter");
assert.equal(rows("matter_ready").length + rows("clearance_ready").length, 0);
assert.equal(rows("portfolio_matter")[0].stage, "Registered");
assert.match(rows("matter_notice")[0].body, /registration/);
db.close();
console.log(
  "Clearance, stale decisions, holds and simulated registration passed",
);
