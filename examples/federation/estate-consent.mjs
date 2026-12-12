import { preparedAddress } from "../demo-endpoint.mjs";
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../house-buying/portal/record-installer.mjs";

export const decisionPeers = [
  { role: "buyer", address: preparedAddress("127.0.0.1:49545") },
  { role: "seller", address: preparedAddress("127.0.0.1:49546") },
];

export const decisionFields = {
  case_id: "text",
  revision: "integer",
  price_pence: "integer",
  proposal_id: "text",
  decision: "text",
  decision_id: "text",
};

export function addEstateConsent(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE peer_price_decision (
  case_id TEXT NOT NULL, revision INTEGER NOT NULL, price_pence INTEGER NOT NULL,
  proposal_id TEXT NOT NULL REFERENCES proposal_receipt(proposal_id),
  role TEXT NOT NULL CHECK(role IN ('buyer','seller')),
  decision TEXT NOT NULL CHECK(decision IN ('accept','decline')),
  decision_id TEXT NOT NULL UNIQUE CHECK(length(decision_id) BETWEEN 1 AND 128),
  PRIMARY KEY(case_id,revision,role),
  FOREIGN KEY(case_id,revision) REFERENCES offer_circulation(case_id,revision)
) STRICT;
CREATE TRIGGER apply_peer_price_decision AFTER INSERT ON peer_price_decision BEGIN
  UPDATE offer SET status=CASE NEW.decision WHEN 'decline' THEN 'superseded' ELSE 'accepted' END
    WHERE case_id=NEW.case_id AND revision=NEW.revision AND price_pence=NEW.price_pence
      AND status='proposed' AND (NEW.decision='decline' OR 2=(
        SELECT count(*) FROM peer_price_decision WHERE case_id=NEW.case_id AND revision=NEW.revision AND decision='accept'));
END;
`,
  );
  const install = recordInstaller(
    stage,
    records,
    "peer_price_decision",
    "decision_id",
    decisionFields,
  );
  const fields = Object.keys(decisionFields);
  for (const { role } of decisionPeers) {
    install(role + "_price_decision", fields, fields, [
      [
        "write",
        `INSERT INTO peer_price_decision(case_id,revision,price_pence,proposal_id,role,decision,decision_id)
       SELECT ?1,?2,?3,?4,'${role}',?5,?6 FROM offer o
       JOIN proposal_receipt r USING(case_id,revision,price_pence)
       JOIN offer_circulation c USING(case_id,revision,price_pence)
       WHERE o.case_id=?1 AND o.revision=?2 AND o.price_pence=?3 AND r.proposal_id=?4 AND o.status='proposed'
         AND ?5 IN ('accept','decline') AND NOT EXISTS(SELECT 1 FROM offer later WHERE later.case_id=?1 AND later.revision>?2)
       ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT ${fields} FROM peer_price_decision WHERE case_id=?1 AND revision=?2 AND price_pence=?3
        AND proposal_id=?4 AND role='${role}' AND decision=?5 AND decision_id=?6`,
      ],
    ]);
  }
}
