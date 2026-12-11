import { installMilestoneReceipt } from "./milestone-receipt.mjs";
import { installEstateDates } from "./date-consent.mjs";
// Exercise the exact SQL installed in the signed application, including replay after agreement.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import {
  mkdtempSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  addOfferCoordination,
  addPeerProposal,
} from "../conveyancing/portal/offer-coordination.mjs";
import { addEstateConsent } from "./estate-consent.mjs";
const stage = mkdtempSync(join(tmpdir(), "fg-estate-consent-"));
const db = new DatabaseSync(":memory:");
try {
  mkdirSync(join(stage, "statements"));
  const schema = join(stage, "schema.sql");
  writeFileSync(schema, "CREATE TABLE listing(case_id TEXT PRIMARY KEY);");
  const records = { capabilities: {} };
  addOfferCoordination(stage, records);
  addPeerProposal(stage, records);
  addEstateConsent(stage, records);
  installEstateDates(stage, records);
  installMilestoneReceipt(stage, records);
  db.exec(readFileSync(schema, "utf8"));
  const id = "FG-CONV-001",
    price = 61500000;
  db.prepare("INSERT INTO listing VALUES(?)").run(id);
  function call(action, ...args) {
    const params = Object.fromEntries(args.map((v, i) => [String(i + 1), v]));
    db.exec("BEGIN");
    try {
      let result;
      for (const s of records.capabilities[action].config.statements) {
        const stmt = db.prepare(
          readFileSync(join(stage, "statements", s.id + ".sql"), "utf8"),
        );
        if (s.mode === "write") stmt.run(params);
        else result = stmt.get(params);
      }
      assert.ok(result, "No matching receipt");
      db.exec("COMMIT");
      return { ...result };
    } catch (e) {
      db.exec("ROLLBACK");
      throw e;
    }
  }
  function vote(role, rev, proposal, decision, receipt, amount = price) {
    return call(
      role + "_price_decision",
      id,
      rev,
      amount,
      proposal,
      decision,
      receipt,
    );
  }
  function status(rev) {
    return db.prepare("SELECT status FROM offer WHERE revision=?").get(rev)
      .status;
  }
  call("receive_peer_proposal", id, 2, price, "p2");
  assert.throws(
    () => vote("buyer", 2, "p2", "accept", "b2"),
    /No matching receipt/,
  );
  call("circulate_survey_offer", id, 2, price);
  assert.throws(
    () => call("buyer_date_proposal", id, 2, "p2", 1, 31, "early-day"),
    /No matching receipt/,
  );
  const buyer = vote("buyer", 2, "p2", "accept", "b2");
  assert.equal(status(2), "proposed");
  assert.deepEqual(vote("buyer", 2, "p2", "accept", "b2"), buyer);
  assert.throws(
    () => vote("buyer", 2, "p2", "decline", "b2"),
    /No matching receipt/,
  );
  assert.throws(
    () => vote("seller", 2, "p2", "accept", "b2"),
    /No matching receipt/,
  );
  assert.throws(
    () => vote("seller", 2, "p2", "accept", "s2", price + 1),
    /No matching receipt/,
  );
  vote("seller", 2, "p2", "decline", "s2");
  assert.equal(status(2), "superseded");
  call("receive_peer_proposal", id, 3, price, "p3");
  call("circulate_survey_offer", id, 3, price);
  assert.throws(
    () => vote("seller", 2, "p2", "accept", "stale"),
    /No matching receipt/,
  );
  assert.throws(
    () => vote("seller", 3, "p2", "accept", "wrong-proposal"),
    /No matching receipt/,
  );
  vote("seller", 3, "p3", "accept", "s3");
  assert.equal(status(3), "proposed");
  vote("buyer", 3, "p3", "accept", "b3");
  assert.equal(status(3), "accepted");
  assert.deepEqual(vote("buyer", 2, "p2", "accept", "b2"), buyer);
  assert.equal(
    db.prepare("SELECT count(*) n FROM peer_price_decision").get().n,
    4,
  );
  console.log(
    "Two circulated revisions, four immutable client receipts. Decline superseded revision 2. Only two matching acceptances concluded revision 3. Duplicate, stale, changed-price and cross-role receipt cases passed.",
  );
  const propose = (role, sequence, day, key) =>
    call(role + "_date_proposal", id, 3, "p3", sequence, day, key);
  const matched = () => db.prepare("SELECT * FROM peer_agreed_day").get();
  const first = propose("buyer", 1, 30, "d1");
  propose("seller", 1, 32, "d2");
  assert.equal(matched(), undefined);
  propose("buyer", 2, 32, "d3");
  assert.equal(matched().day, 32);
  const notice = (phase, key, day = 32, source = "p3") =>
    call("receive_milestone", id, 3, price, source, day, phase, key.repeat(64));
  assert.equal(notice("completed", "a").status, "denied");
  assert.equal(notice("exchanged", "b", 31).status, "denied");
  assert.equal(notice("exchanged", "b", 32, "p2").status, "denied");
  const exchanged = notice("exchanged", "b");
  assert.deepEqual(notice("exchanged", "b"), exchanged);
  assert.equal(notice("exchanged", "c").status, "denied");
  const completed = notice("completed", "a");
  assert.deepEqual(notice("completed", "a"), completed);
  assert.equal(db.prepare("SELECT count(*) n FROM peer_milestone").get().n, 2);
  console.log(
    "Estate milestone receipts required matched current terms, day and prior exchange. Replays preserved two receipts.",
  );
  assert.deepEqual(propose("buyer", 1, 30, "d1"), first);
  assert.equal(matched().buyer_receipt, "d3");
  assert.throws(
    () => propose("buyer", 2, 33, "different"),
    /No matching receipt/,
  );
  propose("seller", 3, 34, "d4");
  assert.equal(matched(), undefined);
  assert.throws(
    () => propose("seller", 2, 32, "delayed"),
    /No matching receipt/,
  );
  assert.throws(
    () => call("seller_date_proposal", id, 2, "p2", 4, 34, "stale-price"),
    /No matching receipt/,
  );
  console.log(
    "Date projection requires an accepted current price and two matching current instructions. An amendment invalidated the match; duplicate and out-of-order delivery preserved the latest revisions.",
  );
} finally {
  db.close();
  rmSync(stage, { recursive: true, force: true });
}
