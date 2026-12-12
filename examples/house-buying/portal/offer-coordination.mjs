import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "./record-installer.mjs";

export function addOfferCoordination(stage, def) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE offer(case_id TEXT NOT NULL REFERENCES listing(case_id),revision INTEGER NOT NULL CHECK(revision>1),price_pence INTEGER NOT NULL CHECK(price_pence BETWEEN 1 AND 100000000000),status TEXT NOT NULL CHECK(status IN ('proposed','accepted','superseded')),PRIMARY KEY(case_id,revision)) STRICT;
CREATE TABLE offer_circulation(case_id TEXT NOT NULL,revision INTEGER NOT NULL,price_pence INTEGER NOT NULL,
 PRIMARY KEY(case_id,revision), FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)) STRICT;
`,
  );
  const route = recordInstaller(stage, def, "offer_circulation", "case_id", {
    case_id: "text",
    revision: "integer",
    price_pence: "integer",
    status: "text",
  });
  const fields = ["case_id", "revision", "price_pence"];
  const delivered = [...fields, "status"];
  route("receive_survey_offer", delivered, delivered, [
    [
      "write",
      "INSERT INTO offer SELECT ?1,?2,?3,?4 WHERE ?1='FG-CONV-001' AND EXISTS(SELECT 1 FROM listing WHERE case_id=?1) ON CONFLICT(case_id,revision) DO UPDATE SET status=excluded.status WHERE offer.price_pence=excluded.price_pence AND offer.status='proposed'",
    ],
    [
      "read",
      "SELECT case_id,revision,price_pence,status FROM offer WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND status=?4",
    ],
  ]);
  const current = "case_id=?1 AND case_id='FG-CONV-001' AND status='proposed'";
  route("pending_survey_offer", ["case_id"], fields, [
    [
      "read",
      "SELECT case_id,revision,price_pence FROM offer WHERE " +
        current +
        " ORDER BY revision DESC LIMIT 1",
    ],
  ]);
  route("circulate_survey_offer", fields, fields, [
    [
      "write",
      "INSERT INTO offer_circulation SELECT case_id,revision,price_pence FROM offer WHERE " +
        current +
        " AND revision=?2 AND price_pence=?3 ON CONFLICT DO NOTHING",
    ],
    [
      "read",
      "SELECT c.* FROM offer_circulation c JOIN offer o USING(case_id,revision,price_pence) WHERE c.case_id=?1 AND c.revision=?2 AND c.price_pence=?3 AND o.status='proposed'",
    ],
  ]);
}

// The network-facing proposal can introduce a price. Acceptance belongs to separate client decisions.
export function addPeerProposal(stage, def) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE proposal_receipt(case_id TEXT NOT NULL REFERENCES listing(case_id),
  revision INTEGER NOT NULL CHECK(revision>1), price_pence INTEGER NOT NULL CHECK(price_pence BETWEEN 1 AND 100000000000),
  proposal_id TEXT NOT NULL UNIQUE CHECK(length(proposal_id) BETWEEN 1 AND 128), PRIMARY KEY(case_id,revision)) STRICT;
CREATE TRIGGER project_peer_offer AFTER INSERT ON proposal_receipt BEGIN
  INSERT INTO offer VALUES(NEW.case_id,NEW.revision,NEW.price_pence,'proposed');
END;`,
  );
  const fields = ["case_id", "revision", "price_pence", "proposal_id"];
  recordInstaller(stage, def, "proposal_receipt", "case_id", {
    case_id: "text",
    revision: "integer",
    price_pence: "integer",
    proposal_id: "text",
  })("receive_peer_proposal", fields, fields, [
    [
      "write",
      `INSERT INTO proposal_receipt SELECT ?1,?2,?3,?4
        WHERE EXISTS(SELECT 1 FROM listing WHERE case_id=?1)
          AND ?2=coalesce((SELECT max(revision) FROM offer WHERE case_id=?1),1)+1
          AND NOT EXISTS(SELECT 1 FROM offer WHERE case_id=?1 AND status='proposed')
        ON CONFLICT DO NOTHING`,
    ],
    [
      "read",
      `SELECT r.* FROM proposal_receipt r JOIN offer o USING(case_id,revision,price_pence)
        WHERE r.case_id=?1 AND r.revision=?2 AND r.price_pence=?3 AND r.proposal_id=?4 AND o.status='proposed'
          AND NOT EXISTS(SELECT 1 FROM offer later WHERE later.case_id=r.case_id AND later.revision>r.revision)`,
    ],
  ]);
}
