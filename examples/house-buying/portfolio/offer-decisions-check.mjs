import plans from "../../../sdk/tests/house-record-plan.cjs";
import guard from "../../../sdk/tests/house-guard.cjs";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
const read = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
const db = new DatabaseSync(":memory:");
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
  db.exec(`INSERT INTO sale VALUES ('sale','Title','18 Willow Avenue',62500000);
 INSERT INTO matter_assignment(tenant,actor,case_id) VALUES('local','b','sale'),('local','s','sale'),('local','other','sale');
 INSERT INTO matter_workspace_entry VALUES ('local','b','sale','buyer'),('local','s','sale','seller'),('local','other','sale','buyer');
 INSERT INTO participant VALUES ('sale','buyer','b','b','b',1,5),('sale','seller','s','s','s',1,10);`);
  const generated = new Map(guard(JSON.parse(
    readFileSync(new URL("guard.json", import.meta.url), "utf8"),
  )).map(({ name, text }) => [name, text]));
  const prepareRecord = (name) => db.prepare(generated.get(name) ?? read("statements/" + name));
  const app = JSON.parse(
    readFileSync(new URL("application.json", import.meta.url), "utf8"),
  );
  for (const cap of Object.values(app.capabilities)) {
    for (const statement of cap.config.statements ?? []) {
      assert.deepEqual(
        prepareRecord(statement.id)
          .columns()
          .map((c) => c.name),
        statement.columns,
        statement.id,
      );
    }
  }
  const detail = prepareRecord("matter_detail_price"),
    open = prepareRecord("price_open"),
    write = prepareRecord("price_record"),
    receipt = prepareRecord("price_receipt");
  const price = () =>
    db.prepare("SELECT price_pence FROM active_deal WHERE case_id='sale'").get()
      ?.price_pence;
  const args = (actor) => [
    "local",
    actor,
    "sale",
    2,
    62000000,
    actor === "b" ? "buyer" : "seller",
    "accept_price",
  ];
  function vote(input, ok) {
    db.exec("BEGIN IMMEDIATE");
    assert.equal(write.run(...input).changes, ok ? 1 : 0);
    const result = receipt.get(...input);
    assert.equal(result.recorded, ok ? 1 : 0);
    db.exec("COMMIT");
    return result.result;
  }
  const buyer = args("b"),
    seller = args("s");
  const offer = (actor) => detail.get("local", actor, "sale");
  assert.equal(offer("b").price_task, "");
  assert.equal(
    db
      .prepare(read("../coordinator/statements/receive_proposal"))
      .run("sale", 2, 62000000).changes,
    1,
  );
  assert.equal(price(), undefined);
  assert.match(offer("b").price_summary, /£620,000.00/);
  assert.equal(offer("other").price_task, "");
  assert.equal(open.get(...buyer.slice(0, 5)).eligible, 1);
  for (const [index, value] of [
    [0, "foreign"],
    [1, "other"],
    [2, "another"],
    [3, 3],
    [4, 1],
    [5, "seller"],
  ]) {
    const bad = buyer.slice();
    bad[index] = value;
    vote(bad, false);
  }
  db.exec("SAVEPOINT decline");
  const no = seller.slice();
  no[6] = "decline_price";
  assert.equal(voteWithoutBegin(no), "Revised offer declined");
  assert.equal(price(), 62500000);
  assert.equal(offer("b").price_task, "");
  db.exec("ROLLBACK TO decline; RELEASE decline");
  assert.equal(vote(buyer, true), "Acceptance recorded");
  assert.equal(offer("b").price_task, "");
  vote(buyer, false);
  assert.equal(price(), undefined);
  db.exec("SAVEPOINT revoked;DELETE FROM matter_assignment WHERE actor='b'");
  assert.equal(open.get(...seller.slice(0, 5)).eligible, 0);
  assert.equal(write.run(...seller).changes, 0);
  db.exec("ROLLBACK TO revoked;RELEASE revoked");
  assert.equal(vote(seller, true), "Both parties accepted");
  assert.equal(price(), 62000000);
  assert.equal(offer("b").price_task, "");
  vote(seller, false);
  assert.equal(
    db
      .prepare(
        "SELECT count(*) AS n FROM case_event WHERE event='offer_accepted' AND revision=2",
      )
      .get().n,
    1,
  );
  console.log(
    "Offer dual consent, decline, stale revision, party revocation, isolation and replay passed.",
  );
  function voteWithoutBegin(input) {
    assert.equal(write.run(...input).changes, 1);
    return receipt.get(...input).result;
  }
} finally {
  db.close();
}
