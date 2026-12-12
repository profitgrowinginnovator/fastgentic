// A verified buyer review and an empty paired seller workspace are required.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { relayEnquiry } from "./enquiry-relay.mjs";
const [source, target] = process.argv.slice(2);
if (!source || !target)
  throw Error(
    "Supply the completed buyer legal deployment and an empty paired seller deployment",
  );
const buyer = resolve(source),
  seller = resolve(target);
const db = new DatabaseSync(join(seller, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  const questions = () =>
    db
      .prepare(
        "SELECT review_task,revision,status FROM question WHERE case_id=? AND subject=?",
      )
      .all("FG-CONV-001", "extension-certificate");
  assert.equal(questions().length, 0);
  const received = await relayEnquiry(buyer, seller);
  assert.ok(received && received.review_task && received.revision === 1);
  const expected = [
    { review_task: received.review_task, revision: 1, status: "open" },
  ];
  assert.deepEqual(
    questions().map((r) => ({ ...r })),
    expected,
  );
  assert.equal(await relayEnquiry(buyer, seller), undefined);
  assert.deepEqual(
    questions().map((r) => ({ ...r })),
    expected,
  );
  console.log(
    "Verified automatic countersigned enquiry delivery and replay",
    JSON.stringify(expected),
  );
} finally {
  db.close();
}
