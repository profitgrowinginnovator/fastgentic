import { preparedAddress } from "../demo-endpoint.mjs";
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";

export const milestonePeer = {
  role: "coordinator",
  address: preparedAddress("127.0.0.1:49553"),
  target: "receive_milestone",
  route: "coordinator_milestones",
};

export function installMilestoneReceipt(stage, records) {
  const fields = {
    case_id: "text",
    revision: "integer",
    price_pence: "integer",
    proposal_id: "text",
    day: "integer",
    phase: "text",
    milestone_id: "text",
  };
  const names = Object.keys(fields);
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE peer_milestone(case_id TEXT NOT NULL,revision INTEGER NOT NULL,price_pence INTEGER NOT NULL,proposal_id TEXT NOT NULL REFERENCES proposal_receipt(proposal_id), day INTEGER NOT NULL, phase TEXT NOT NULL CHECK(phase IN ('exchanged','completed')),milestone_id TEXT NOT NULL UNIQUE CHECK(length(milestone_id)=64 AND milestone_id NOT GLOB '*[^a-f0-9]*'), PRIMARY KEY(case_id,revision,phase)) STRICT;
`,
  );
  recordInstaller(stage, records, "peer_milestone", "milestone_id", {
    ...fields,
    status: "text",
  })(
    milestonePeer.target,
    names,
    [...names, "status"],
    [
      [
        "write",
        `INSERT INTO peer_milestone SELECT ?1,?2,?3,?4,?5,?6,?7 FROM peer_agreed_day d JOIN proposal_receipt r USING(case_id,revision)
    WHERE d.case_id=?1 AND d.revision=?2 AND r.price_pence=?3 AND r.proposal_id=?4 AND d.day=?5 AND length(?7)=64 AND ?7 NOT GLOB '*[^a-f0-9]*' AND (?6='exchanged' OR (?6='completed' AND EXISTS(SELECT 1 FROM peer_milestone prior WHERE prior.case_id=?1 AND prior.revision=?2 AND prior.price_pence=?3 AND prior.proposal_id=?4 AND prior.day=?5 AND prior.phase='exchanged'))) ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT ${names},'accepted' status FROM peer_milestone WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND proposal_id=?4 AND day=?5 AND phase=?6 AND milestone_id=?7 UNION ALL SELECT ?1,?2,?3,?4,?5,?6,?7,'denied' LIMIT 1`,
      ],
    ],
  );
}
