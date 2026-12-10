import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";
export function installSellerDecision(stage, app) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE seller_response_outbox(case_id TEXT NOT NULL,subject TEXT NOT NULL,review_task TEXT NOT NULL,
  revision INTEGER NOT NULL,evidence TEXT NOT NULL,response_id TEXT NOT NULL UNIQUE,reason TEXT NOT NULL,
  delivered INTEGER NOT NULL DEFAULT 0 CHECK(delivered IN (0,1)),PRIMARY KEY(case_id,subject,revision)) STRICT;
CREATE TABLE buyer_decision_receipt(case_id TEXT NOT NULL,subject TEXT NOT NULL,review_task TEXT NOT NULL,
 revision INTEGER NOT NULL,evidence TEXT NOT NULL,decision TEXT NOT NULL CHECK(decision IN ('reopen','accept')),
 response_id TEXT NOT NULL REFERENCES seller_response_outbox(response_id), decision_id TEXT NOT NULL UNIQUE, PRIMARY KEY(case_id,subject,revision),FOREIGN KEY(case_id,subject) REFERENCES question) STRICT;
CREATE TRIGGER apply_buyer_decision AFTER INSERT ON buyer_decision_receipt BEGIN
 UPDATE question SET revision=revision+1,status=CASE NEW.decision WHEN 'accept' THEN 'closed' ELSE 'open' END,
 reason=CASE NEW.decision WHEN 'accept' THEN 'Buyer conveyancer accepted this evidence.' ELSE 'Buyer conveyancer requested further evidence.' END
 WHERE case_id=NEW.case_id AND subject=NEW.subject AND review_task=NEW.review_task AND revision=NEW.revision AND evidence=NEW.evidence AND status='authorised';
 SELECT CASE WHEN changes()<>1 THEN RAISE(ABORT,'Stale buyer decision') END;
END;`,
  );
  const types = {
    case_id: "text",
    subject: "text",
    review_task: "text",
    revision: "integer",
    evidence: "text",
    decision: "text",
    response_id: "text",
    decision_id: "text",
  };
  const keys = Object.keys(types);
  recordInstaller(
    stage,
    app,
    "buyer_decision_receipt",
    "decision_id",
    types,
  )("receive_buyer_decision", keys, keys, [
    [
      "write",
      `INSERT INTO buyer_decision_receipt SELECT ?1,?2,?3,?4,?5,?6,?7,?8 FROM question
 WHERE case_id=?1 AND subject=?2 AND review_task=?3 AND revision=?4 AND evidence=?5 AND status='authorised'
 AND EXISTS(SELECT 1 FROM seller_response_outbox WHERE case_id=?1 AND subject=?2 AND review_task=?3 AND revision=?4 AND evidence=?5 AND response_id=?7)
 AND EXISTS(SELECT 1 FROM artifact WHERE case_id=?1 AND document=?2 AND digest=?5) ON CONFLICT DO NOTHING`,
    ],
    [
      "read",
      "SELECT * FROM buyer_decision_receipt WHERE case_id=?1 AND subject=?2 AND review_task=?3 AND revision=?4 AND evidence=?5 AND decision=?6 AND response_id=?7 AND decision_id=?8",
    ],
  ]);
  const replyTypes = {
    case_id: "text",
    subject: "text",
    review_task: "text",
    revision: "integer",
    evidence: "text",
    response_id: "text",
    reason: "text",
  };
  const fields = Object.keys(replyTypes);
  const outbox = recordInstaller(
    stage,
    app,
    "seller_response_outbox",
    "response_id",
    replyTypes,
  );
  const where =
    "case_id=?1 AND subject=?2 AND review_task=?3 AND revision=?4 AND evidence=?5 AND response_id=?6 AND reason=?7";
  const receipt =
    "SELECT case_id,subject,review_task,revision,evidence,response_id,reason FROM seller_response_outbox WHERE " +
    where;
  outbox("queue_response", fields, fields, [
    [
      "write",
      `INSERT INTO seller_response_outbox(case_id,subject,review_task,revision,evidence,response_id,reason)
   SELECT ?1,?2,?3,?4,?5,?6,?7 FROM question WHERE case_id=?1 AND subject=?2 AND review_task=?3 AND revision=?4 AND evidence=?5 AND reason=?7 AND status='authorised'
   ON CONFLICT DO NOTHING`,
    ],
    ["read", receipt],
  ]);
  outbox("ack_response", fields, fields, [
    ["write", "UPDATE seller_response_outbox SET delivered=1 WHERE " + where],
    ["read", receipt + " AND delivered=1"],
  ]);
}
