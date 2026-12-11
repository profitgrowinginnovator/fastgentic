import { preparedAddress } from "../demo-endpoint.mjs";
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";

export const datePeers = [
  { role: "buyer", address: preparedAddress("127.0.0.1:49549") },
  { role: "seller", address: preparedAddress("127.0.0.1:49550") },
];
const keys = ["case_id", "revision", "proposal_id", "sequence", "day"];
const types = {
  case_id: "text",
  revision: "integer",
  proposal_id: "text",
  sequence: "integer",
  day: "integer",
  date_id: "text",
};

export function installClientDates(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE client_date(case_id TEXT NOT NULL, revision INTEGER NOT NULL, sequence INTEGER NOT NULL CHECK(sequence BETWEEN 1 AND 32),
  day INTEGER NOT NULL CHECK(day BETWEEN 1 AND 365), PRIMARY KEY(case_id,revision,sequence),
  FOREIGN KEY(case_id,revision) REFERENCES client_instruction(case_id,revision)) STRICT;
`,
  );
  const add = recordInstaller(stage, records, "client_date", "case_id", types);
  const current =
    "t.revision=(SELECT max(revision) FROM client_terms WHERE case_id=t.case_id) AND i.decision='accept'";
  const seq =
    "coalesce((SELECT max(sequence) FROM client_date d WHERE d.case_id=t.case_id AND d.revision=t.revision),0)";
  add(
    "current_date_instruction",
    ["case_id"],
    keys,
    [
      [
        "read",
        `SELECT t.case_id,t.revision,t.proposal_id,${seq} sequence,coalesce((SELECT day FROM client_date d WHERE d.case_id=t.case_id AND d.revision=t.revision ORDER BY sequence DESC LIMIT 1),0) day FROM client_terms t JOIN client_instruction i USING(case_id,revision) WHERE t.case_id=?1 AND ${current}`,
      ],
    ],
    "current_day",
  );
  add(
    "share_completion_day",
    keys,
    keys,
    [
      [
        "write",
        `INSERT INTO client_date SELECT ?1,?2,?4,?5 FROM client_terms t JOIN client_instruction i USING(case_id,revision)
      WHERE t.case_id=?1 AND t.revision=?2 AND t.proposal_id=?3 AND ${current} AND ?4=${seq}+1 ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT t.case_id,t.revision,t.proposal_id,d.sequence,d.day FROM client_terms t JOIN client_instruction i USING(case_id,revision) JOIN client_date d USING(case_id,revision)
      WHERE t.case_id=?1 AND t.revision=?2 AND t.proposal_id=?3 AND d.sequence=?4 AND d.day=?5 AND ${current} AND d.sequence=${seq}`,
      ],
    ],
    "share_day",
  );
}

export function installEstateDates(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE peer_date(case_id TEXT NOT NULL,revision INTEGER NOT NULL,proposal_id TEXT NOT NULL REFERENCES proposal_receipt(proposal_id),
  role TEXT NOT NULL CHECK(role IN ('buyer','seller')), sequence INTEGER NOT NULL CHECK(sequence BETWEEN 1 AND 32),day INTEGER NOT NULL CHECK(day BETWEEN 1 AND 365),
  date_id TEXT NOT NULL UNIQUE CHECK(length(date_id) BETWEEN 1 AND 128),PRIMARY KEY(case_id,revision,role,sequence),
  FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)) STRICT;
CREATE VIEW latest_peer_date AS SELECT d.* FROM peer_date d WHERE NOT EXISTS(SELECT 1 FROM peer_date n WHERE n.case_id=d.case_id AND n.revision=d.revision AND n.role=d.role AND n.sequence>d.sequence);
CREATE VIEW peer_agreed_day AS SELECT b.case_id,b.revision,b.day,b.date_id buyer_receipt,s.date_id seller_receipt
 FROM latest_peer_date b JOIN latest_peer_date s USING(case_id,revision,proposal_id,day)
 JOIN offer o USING(case_id,revision) WHERE b.role='buyer' AND s.role='seller' AND o.status='accepted'
 AND o.revision=(SELECT max(revision) FROM offer WHERE case_id=b.case_id);
`,
  );
  const add = recordInstaller(stage, records, "peer_date", "date_id", types);
  const fields = [...keys, "date_id"];
  for (const { role } of datePeers)
    add(role + "_date_proposal", fields, fields, [
      [
        "write",
        `INSERT INTO peer_date SELECT ?1,?2,?3,'${role}',?4,?5,?6 FROM offer o JOIN proposal_receipt r USING(case_id,revision,price_pence)
      WHERE o.case_id=?1 AND o.revision=?2 AND r.proposal_id=?3 AND o.status='accepted'
      AND o.revision=(SELECT max(revision) FROM offer WHERE case_id=?1)
      AND ?4>coalesce((SELECT max(sequence) FROM peer_date WHERE case_id=?1 AND revision=?2 AND role='${role}'),0) ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT ${fields} FROM peer_date WHERE case_id=?1 AND revision=?2 AND proposal_id=?3 AND role='${role}' AND sequence=?4 AND day=?5 AND date_id=?6`,
      ],
    ]);
}
