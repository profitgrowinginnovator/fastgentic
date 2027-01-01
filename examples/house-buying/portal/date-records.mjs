import plans from "../../../sdk/tests/house-record-plan.cjs";
import { appendFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "./record-installer.mjs";

export function addDateProposals(stage, definitions) {
  const setDate = plans.lookup(new URL("../coordinator/",import.meta.url),"statements/set_date_set")
    .trim()
    .replaceAll("?1", "NEW.case_id")
    .replaceAll("?2", "NEW.revision")
    .replaceAll("?3", "NEW.day");
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE date_proposal(case_id TEXT NOT NULL,revision INTEGER NOT NULL,role TEXT NOT NULL CHECK(role IN ('buyer','seller')),sequence INTEGER NOT NULL,day INTEGER NOT NULL,PRIMARY KEY(case_id,revision,role,sequence)) STRICT;
CREATE VIEW current_date_proposal AS SELECT p.* FROM date_proposal p WHERE NOT EXISTS
 (SELECT 1 FROM date_proposal n WHERE n.case_id=p.case_id AND n.revision=p.revision AND n.role=p.role AND n.sequence>p.sequence);
CREATE TRIGGER require_matching_dates BEFORE INSERT ON completion_calendar WHEN
 (SELECT count(*) FROM current_date_proposal WHERE case_id=NEW.case_id AND revision=NEW.revision AND day=NEW.due_day)<>2
 BEGIN SELECT RAISE(IGNORE); END;
CREATE TRIGGER agree_matching_dates AFTER INSERT ON date_proposal WHEN
 (SELECT count(*) FROM current_date_proposal WHERE case_id=NEW.case_id AND revision=NEW.revision AND day=NEW.day)=2
 BEGIN ${setDate}; END;
`,
  );
  const types = {
    case_id: "text",
    revision: "integer",
    previous: "integer",
    day: "integer",
    sequence: "integer",
    buyer_day: "integer",
    seller_day: "integer",
    buyer_sequence: "integer",
    seller_sequence: "integer",
    agreed_day: "integer",
  };
  const route = recordInstaller(
    stage,
    definitions,
    "date_proposal",
    "case_id",
    types,
  );
  const select = (field, role) =>
    `COALESCE((SELECT p.${field} FROM current_date_proposal p WHERE p.case_id=o.case_id AND p.revision=o.revision AND p.role='${role}'),0)`;
  route(
    "date_proposals",
    ["case_id"],
    [
      "revision",
      "buyer_day",
      "seller_day",
      "buyer_sequence",
      "seller_sequence",
      "agreed_day",
    ],
    [
      [
        "read",
        `SELECT o.revision,${select("day", "buyer")} AS buyer_day,${select("day", "seller")} AS seller_day,${select("sequence", "buyer")} AS buyer_sequence,${select("sequence", "seller")} AS seller_sequence,COALESCE(c.due_day,0) AS agreed_day FROM offer o LEFT JOIN completion_calendar c USING(case_id,revision) WHERE o.case_id=?1 AND o.case_id='FG-CONV-001' AND o.status='accepted'`,
      ],
    ],
  );
  for (const role of ["buyer", "seller"]) {
    route(
      role + "_suggest_date",
      ["case_id", "revision", "previous", "day"],
      ["day", "sequence"],
      [
        [
          "write",
          `INSERT INTO date_proposal SELECT d.case_id,d.revision,'${role}',?3+1,?4 FROM active_deal d JOIN participant p ON p.case_id=d.case_id AND p.role='${role}' WHERE d.case_id=?1 AND d.case_id='FG-CONV-001' AND d.revision=?2 AND ?4 BETWEEN p.earliest AND p.latest AND ?3 BETWEEN 0 AND 31 AND ?3=COALESCE((SELECT max(sequence) FROM date_proposal WHERE case_id=?1 AND revision=?2 AND role='${role}'),0) AND NOT EXISTS(SELECT 1 FROM completion_calendar c WHERE c.case_id=d.case_id AND c.revision=d.revision) ON CONFLICT DO NOTHING`,
        ],
        [
          "read",
          `SELECT day,sequence FROM current_date_proposal WHERE case_id=?1 AND revision=?2 AND role='${role}' AND sequence=?3+1 AND day=?4`,
        ],
      ],
    );
  }
}
