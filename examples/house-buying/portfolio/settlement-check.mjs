import plans from "../../../sdk/tests/house-record-plan.cjs";
// Synthetic issuer fixtures. No signature, inference, money or title transfer.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { createHash } from "node:crypto";

const read = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
import guard from "../../../sdk/tests/house-guard.cjs";
const operations = guard(JSON.parse(readFileSync(new URL("guard.json", import.meta.url), "utf8")));
const decision = (step) => db.prepare(operations.find((op) => op.step === step).text);
const db = new DatabaseSync(":memory:");
const hash = (value) => createHash("sha256").update(value).digest("hex");
try {
  db.exec("PRAGMA foreign_keys=ON");
  for (const name of [
    "../coordinator/schema",
    "membership",
    "workspace-entry",
    "documents",
    "document-assets",
    "document-reviews",
    "document-submissions",
    "document-publications",
    "document-approvals",
    "settlement-tasks",
    "offer-decisions",
  ])
    db.exec(read(name));
  const prepareRecord = (name) => db.prepare(read("statements/" + name));
  const issue = db.prepare("INSERT INTO matter_mandate VALUES (?,?,?,?,?,?)");
  const detail = prepareRecord("matter_detail_price");
  const open = decision("check");
  const commit = decision("apply");
  const receipt = decision("result");
  const view = (actor) => detail.get("local", actor, "sale");
  const actions = JSON.parse(read("workspace.json")).detail.tasks;
  const app = JSON.parse(read("application.json"));
  const tasks = {};
  db.exec(
    "INSERT INTO sale VALUES ('sale','Title','18 Willow Avenue',62500000)",
  );
  for (const [capability, actor] of Object.entries({
    exchange: "case_owner",
    complete: "case_owner",
    release_keys: "agent",
    register: "registrar",
  })) {
    const config = app.capabilities[capability].config;
    const event = config.steps[0].value;
    const output = actions.find((a) => a.capability === capability).inputOutput;
    assert.equal(config.steps[3].assignee, "$actor");
    assert.equal(config.steps[3].op, "human_choice");
    assert.equal(
      app.actions[config.steps[3].choices[0]].capability,
      capability,
    );
    const args = ["local", actor, "sale", 1, event, hash(event)];
    db.prepare(
      "INSERT OR IGNORE INTO matter_assignment(tenant,actor,case_id) VALUES('local',?,'sale')",
    ).run(actor);
    issue.run(...args);
    tasks[capability] = { args, output, actor };
  }
  function offer(name) {
    const { actor, output, args } = tasks[name];
    const raw = view(actor)[output];
    const found = open.get(...args);
    assert.equal(Boolean(raw), Boolean(found.eligible));
    if (raw)
      assert.deepEqual(JSON.parse(raw), {
        case_id: "sale",
        revision: 1,
        evidence: args[5],
      });
    return !!raw;
  }
  function deny(args) {
    assert.equal(open.get(...args).eligible, 0);
    assert.equal(commit.run(...args).changes, 0);
    assert.equal(receipt.get(...args).recorded, 0);
  }
  function accept(name) {
    const { args } = tasks[name];
    assert.ok(offer(name));
    assert.equal(commit.run(...args).changes, 1);
    assert.equal(receipt.get(...args).recorded, 1);
    assert.equal(offer(name), false);
    assert.equal(commit.run(...args).changes, 0);
  }
  for (const { args } of Object.values(tasks)) deny(args);
  const exchange = tasks.exchange.args;
  db.exec(`
    INSERT INTO participant VALUES ('sale','buyer','b','b','b',1,5),('sale','seller','s','s','s',6,10);
    INSERT INTO settlement VALUES ('sale',1,50000000,12600000,1000000,100000,15000000,47500000);
    INSERT INTO completion_calendar VALUES ('sale',1,4,0);
  `);
  const fact = db.prepare("INSERT INTO shared_fact VALUES ('sale',1,?,?)");
  fact.run("buyer_legal", hash("buyer"));
  fact.run("seller_legal", hash("seller"));
  deny(exchange);
  db.exec("UPDATE participant SET earliest=2 WHERE role='seller'");
  assert.ok(offer("exchange"));
  for (const [index, value] of [
    [0, "another"],
    [1, "agent"],
    [2, "other"],
    [3, 2],
    [4, "completed"],
    [5, hash("wrong")],
  ]) {
    const wrong = exchange.slice();
    wrong[index] = value;
    deny(wrong);
  }
  db.exec(
    "SAVEPOINT proposal; INSERT INTO offer(case_id,revision,price_pence,status) VALUES('sale',2,62000000,'proposed')",
  );
  deny(exchange);
  assert.match(view("agent").next_step, /revised offer/);
  db.exec(
    "UPDATE offer SET status='superseded' WHERE revision=1; UPDATE offer SET status='accepted' WHERE revision=2",
  );
  deny(exchange);
  db.exec(
    "ROLLBACK TO proposal; RELEASE proposal; SAVEPOINT revoke; DELETE FROM matter_assignment WHERE actor='case_owner'",
  );
  deny(exchange);
  db.exec(
    "ROLLBACK TO revoke; RELEASE revoke; SAVEPOINT change; DELETE FROM shared_fact WHERE kind='buyer_legal'",
  );
  deny(exchange);
  db.exec("ROLLBACK TO change; RELEASE change");
  assert.equal(detail.get("other", "case_owner", "sale"), undefined);
  assert.equal(detail.get("local", "case_owner", "other"), undefined);
  assert.equal(view("agent").exchange_task, "");
  db.exec(
    "SAVEPOINT changed; UPDATE matter_mandate SET evidence=lower(hex(randomblob(32))) WHERE event='exchanged'",
  );
  deny(exchange);
  db.exec("ROLLBACK TO changed; RELEASE changed");
  db.exec(
    "SAVEPOINT fail; CREATE TRIGGER force_abort BEFORE INSERT ON completion_event BEGIN SELECT raise(ABORT,'test failure'); END",
  );
  assert.throws(() => commit.run(...exchange), /test failure/);
  assert.equal(
    db.prepare("SELECT count(*) AS n FROM matter_decision").get().n,
    0,
  );
  db.exec("ROLLBACK TO fail; RELEASE fail");
  accept("exchange");
  assert.equal(view("agent").stage, "Exchanged");
  deny(tasks.complete.args);
  fact.run("confirmed_funds", hash("funds"));
  deny(tasks.complete.args);
  db.exec("UPDATE completion_calendar SET reached=1");
  assert.ok(offer("complete"));
  db.exec("SAVEPOINT stop");
  db.prepare(
    "INSERT INTO completion_event VALUES('sale',1,'legal_escalation',?)",
  ).run(hash("stop"));
  deny(tasks.complete.args);
  db.exec("ROLLBACK TO stop; RELEASE stop");
  db.prepare("INSERT INTO payment_hold VALUES('sale',1,?,NULL)").run(
    hash("alert"),
  );
  assert.match(view("agent").next_step, /on hold/);
  deny(tasks.complete.args);
  db.prepare(read("../coordinator/statements/verify_payee_set")).run(
    "sale",
    1,
    hash("alert"),
    hash("verified"),
  );
  accept("complete");
  assert.equal(view("agent").stage, "Completed");
  assert.equal(view("registrar").release_keys_task, "");
  assert.equal(view("agent").register_task, "");
  accept("release_keys");
  accept("register");
  assert.equal(view("agent").stage, "Registered");
  assert.equal(
    db
      .prepare(
        "SELECT count(*) AS n FROM completion_event JOIN matter_decision USING(case_id,revision,event,evidence)",
      )
      .get().n,
    4,
  );
  console.log(
    "Settlement gates, revocation, replay and four audited decisions passed.",
  );
} finally {
  db.close();
}
