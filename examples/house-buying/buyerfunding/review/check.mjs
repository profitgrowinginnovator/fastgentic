import plans from "../../../../sdk/tests/house-record-plan.cjs";
import { attestations } from "../../../../sdk/tests/record-attestations.mjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
const read = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
const db = new DatabaseSync(":memory:");
db.exec("PRAGMA foreign_keys=ON");
db.exec(read("../schema"));
db.exec(read("assignments"));
const app = JSON.parse(read("application.json"));
const statements = {};
for (const cap of Object.values(app.capabilities)) {
  if (cap.kind !== "fastgentic.sor@1") continue;
  assert.equal(cap.config.provider_route, "funding_store");
  assert(cap.permissions.includes("invoke:funding_store"));
  for (const { id, columns } of cap.config.statements) {
    const stmt = db.prepare(read("statements/" + id));
    if (columns.length)
      assert.deepEqual(
        stmt.columns().map((x) => x.name),
        columns,
      );
    statements[[...plans.load(new URL("./", import.meta.url)).operations].find(([,op])=>op.id===id)[0]] = stmt;
  }
}
const cid = "FG-CONV-001",
  actor = ["local", "reviewer", cid];
const digest = db
  .prepare(
    "SELECT digest FROM review_requirement WHERE finding='gifted_deposit'",
  )
  .get().digest;
const args = [...actor, 1, "gift", 2500000, digest];
const assign = db.prepare(
  "INSERT INTO funding_assignment VALUES(?,?,'buyer',?,?,?,?,?)",
);
assert.throws(() => assign.run("local", "buyer", ...args.slice(2)), /CHECK/);
assign.run(...args);
const {
  funding_tasks: tasks,
  funding_open: open,
  funding_record: write,
  funding_result: result,
} = statements;
function denied(params) {
  assert.equal(open.get(...params).eligible, 0);
  assert.equal(write.run(...params).changes, 0);
  assert.equal(result.get(...params).recorded, 0);
}
denied(args);
const plan = JSON.parse(read("../attestations.json"));
const review = attestations(JSON.parse(read("../application.json")).capabilities, plan);
const clear = db.prepare(review.get(plan.include)[0].sql);
assert.equal(
  clear.run(cid, 1, "gifted_deposit", 1, digest, "a".repeat(64)).changes,
  1,
);
assert.equal(JSON.parse(tasks.get(...actor).funding_task).evidence, args[6]);
for (const [i, v] of [
  "other",
  "buyer",
  "wrong",
  2,
  "savings",
  1,
  "b".repeat(64),
].entries()) {
  const changed = args.with(i, v);
  denied(changed);
  if (i < 3) assert.equal(tasks.get(...changed.slice(0, 3)).funding_task, "");
}
db.exec("SAVEPOINT changed");
db.prepare("UPDATE funding_assignment SET evidence=?").run("c".repeat(64));
denied(args.with(6, "c".repeat(64)));
db.exec("ROLLBACK TO changed; RELEASE changed");
for (const mutation of [
  "UPDATE review_requirement SET version=2 WHERE finding='gifted_deposit'",
  "DELETE FROM review_clearance",
  "UPDATE funding_assignment SET actor='reassigned'",
  "UPDATE funding_evidence SET amount_pence=1 WHERE source='gift'",
  "INSERT INTO offer(case_id,revision,price_pence,status) VALUES ('FG-CONV-001',2,62000000,'proposed')",
]) {
  assert.equal(open.get(...args).eligible, 1);
  db.exec("SAVEPOINT pending");
  db.exec(mutation);
  denied(args);
  assert.equal(tasks.get(...actor).funding_task, "");
  db.exec("ROLLBACK TO pending; RELEASE pending");
}
assert.equal(write.run(...args).changes, 1);
assert.equal(result.get(...args).recorded, 1);
denied(args);
assert.equal(
  db.prepare("SELECT count(*) AS n FROM funding_decision").get().n,
  1,
);
db.close();
console.log(
  "Funding assignments, role isolation, gift clearance, stale decisions and replay passed",
);
