// Exhaustively compare the public indicator to the original and portal exchange statements.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
const sql = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const db = new DatabaseSync(":memory:");
try {
  db.exec(sql("../coordinator/schema.sql"));
  db.exec(sql("./exchange-ready.sql").split("CREATE TRIGGER")[0]);
  const old = db.prepare(sql("../coordinator/statements/exchange_set.sql")),
    current = db.prepare(sql("./exchange-set.sql"));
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
    const entered = (statement) => {
      db.exec("SAVEPOINT command");
      const row = statement.run("case", 1, evidence);
      db.exec("ROLLBACK TO command; RELEASE command");
      return Number(row.changes);
    };
    assert.equal(entered(old), indicator, "original guard " + mask);
    assert.equal(entered(current), indicator, "portal guard " + mask);
    assert.equal(current.run("case", 1, "invalid").changes, 0);
    db.exec("ROLLBACK TO scenario; RELEASE scenario");
  }
  console.log(
    "All 256 readiness combinations matched the released exchange predicate; invalid evidence denied in every combination.",
  );
} finally {
  db.close();
}
