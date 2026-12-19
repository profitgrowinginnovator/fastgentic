// SQL regression using a disposable copy of the factory's synthetic seed.
// Never open or change an installed session or an execution journal.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
const scratch = mkdtempSync(join(tmpdir(), "offer-gates-"));
try {
  const path = join(scratch, "seed.sqlite");
  copyFileSync(join(process.argv[2], "assets/seed.sqlite"), path);
  const db = new DatabaseSync(path);
  try {
    db.exec("PRAGMA foreign_keys=ON");
    const query = (text) => db.prepare(text).all();
    const due = () =>
      query("SELECT task FROM signature_due ORDER BY task").map((r) => r.task);
    const active = () =>
      query("SELECT revision FROM active_deal WHERE case_id='CASE-01'").map(
        (r) => r.revision,
      );
    const apply = db.prepare(
      readFileSync(
        new URL(
          "../../examples/house-buying/portfolio/statements/price_record.sql",
          import.meta.url,
        ),
        "utf8",
      ),
    );
    const decide = (
      actor,
      decision = "accept_price",
      amount = 62500000,
      tenant = "local",
    ) =>
      apply.run({
        1: tenant,
        2: actor,
        3: "CASE-01",
        4: 2,
        5: amount,
        6: actor,
        7: decision,
      }).changes;
    assert.deepEqual(active(), []);
    assert.deepEqual(due(), []);
    assert.equal(decide("buyer", "accept_price", 63500000), 0);
    assert.equal(decide("buyer", "accept_price", 62500000, "other"), 0);
    assert.equal(decide("estate_agent"), 0);
    assert.equal(decide("buyer"), 1);
    assert.equal(decide("buyer"), 0);
    assert.deepEqual(due(), []);
    for (const blocker of [
      "DELETE FROM matter_assignment WHERE actor='buyer' AND case_id='CASE-01'",
      "INSERT INTO payment_hold VALUES('CASE-01',2,'unverified',NULL)",
      "UPDATE offer SET price_pence=62500001 WHERE case_id='CASE-01' AND revision=2",
    ]) {
      db.exec("SAVEPOINT blocked");
      db.exec(blocker);
      assert.equal(decide("seller"), 0);
      assert.deepEqual(due(), []);
      db.exec("ROLLBACK TO blocked; RELEASE blocked");
    }
    db.exec("SAVEPOINT rejected");
    assert.equal(decide("seller", "decline_price"), 1);
    assert.deepEqual(active(), [1]);
    assert.deepEqual(due(), []);
    assert.equal(decide("seller"), 0);
    db.exec("ROLLBACK TO rejected; RELEASE rejected");
    assert.equal(decide("seller"), 1);
    assert.deepEqual(active(), [2]);
    assert.deepEqual(due(), ["docx-review-001", "pmd-review-001"]);
    db.exec("INSERT INTO payment_hold VALUES('CASE-01',2,'unverified',NULL)");
    assert.deepEqual(due(), []);
    assert.equal(query("SELECT * FROM clearance_ready").length, 0);
    assert.equal(query("SELECT * FROM matter_ready").length, 0);
    console.log(
      "Rejection, stale price, revocation, tenant, replay, dual consent and hold passed on copied seed",
    );
  } finally {
    db.close();
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
