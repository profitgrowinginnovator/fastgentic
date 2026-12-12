import assert from "node:assert/strict";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { pairEnquiry, transferEnquiry } from "./enquiry-transfer.mjs";

const [buyer, seller, review] = process.argv.slice(2);
if (!buyer || !seller || !review)
  throw Error(
    "Usage: node enquiry-transfer-check.mjs BUYER_LEGAL_DIR EMPTY_SELLER_DIR REVIEW_EXECUTION",
  );
pairEnquiry(buyer, seller);
pairEnquiry(buyer, seller);
await assert.rejects(
  transferEnquiry(buyer, seller, "local-0-0"),
  /completed buyer-firm contract review/,
);
const received = await transferEnquiry(buyer, seller, review);
assert.deepEqual(await transferEnquiry(buyer, seller, review), received);
const db = new DatabaseSync(join(seller, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  const rows = db
    .prepare(
      "SELECT review_task,question_text,status FROM question WHERE case_id=?",
    )
    .all("FG-CONV-001");
  assert.deepEqual(
    rows.map((r) => [r.review_task, r.question_text, r.status]),
    [[review, received.question_text, "open"]],
  );
  console.log(
    "Seller received one question from countersigned review",
    review,
    received.subject,
  );
} finally {
  db.close();
}
