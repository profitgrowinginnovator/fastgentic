import plans from "../../../sdk/tests/house-record-plan.cjs";
// Exhaustively compare the public indicator to the coordinator exchange command.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
const sql = (name) => name.endsWith(".json")
  ? readFileSync(new URL(name, import.meta.url), "utf8")
  : plans.lookup(new URL("./", import.meta.url),name);
const db = new DatabaseSync(":memory:");
try {
  db.exec(sql("../coordinator/schema"));
  const current = db.prepare(sql("../coordinator/statements/exchange_set"));
  const evidence = "a".repeat(64);
  for (let mask = 0; mask < 256; mask++) {
    db.exec("SAVEPOINT scenario");
    const bit = (i) => Boolean(mask & (1 << i));
    db.prepare("INSERT INTO sale VALUES('case','demo','demo',62500000)").run();
    if (bit(0))
      db.exec(
        "INSERT INTO offer(case_id,revision,price_pence,status) VALUES ('case',2,61500000,'proposed')",
      );
    if (bit(1))
      db.prepare(
        "INSERT INTO completion_event VALUES('case',1,'withdrawn',?)",
      ).run(evidence);
    for (const [i, role] of ["buyer", "seller"].entries()) {
      if (bit(2 + i))
        db.prepare("INSERT INTO participant VALUES ('case',?,?,?,?,31,35)").run(
          role,
          role,
          role,
          role,
        );
      if (bit(4 + i))
        db.prepare("INSERT INTO shared_fact VALUES ('case',1,?,?)").run(
          role + "_legal",
          evidence,
        );
    }
    if (bit(6))
      db.exec(
        "INSERT INTO settlement VALUES('case',1,0,62500000,0,0,0,62500000)",
      );
    if (bit(7))
      db.exec("INSERT INTO completion_calendar VALUES('case',1,32,0)");
    const indicator = db
      .prepare(
        "SELECT EXISTS(SELECT 1 FROM exchange_ready WHERE case_id='case' AND revision=1) ready",
      )
      .get().ready;
    // Bits 0 and 1 are a competing proposal and withdrawal. All six
    // positive conditions must hold for the accepted revision.
    const eligible = Number(mask === 0b11111100);
    assert.equal(indicator, eligible, "indicator " + mask);
    assert.equal(current.run("case", 1, "invalid").changes, 0);
    assert.equal(current.run("case", 2, evidence).changes, 0);
    assert.equal(current.run("other", 1, evidence).changes, 0);
    assert.equal(current.run("case", 1, evidence).changes, eligible, "exchange " + mask);
    assert.equal(current.run("case", 1, evidence).changes, 0, "replay " + mask);
    db.exec("ROLLBACK TO scenario; RELEASE scenario");
  }
  console.log(
    "All 256 readiness combinations matched the shared exchange command. Invalid evidence, wrong case, stale revision and replay denied.",
  );
} finally {
  db.close();
}
