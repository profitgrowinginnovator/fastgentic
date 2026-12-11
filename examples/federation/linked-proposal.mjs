import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";
export const linkedProposalRoute = "receive_linked_proposal";
export function proposalRoute(routes) {
  return ["record_buyer_offer", linkedProposalRoute, "receive_proposal"].find(
    (key) => Object.hasOwn(routes, key),
  );
}
export function installLinkedProposal(stage, records, receiptOnly = false) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE peer_offer_source(case_id TEXT NOT NULL,revision INTEGER NOT NULL,price_pence INTEGER NOT NULL,proposal_id TEXT NOT NULL UNIQUE CHECK(length(proposal_id) BETWEEN 1 AND 128),PRIMARY KEY(case_id,revision)) STRICT;
CREATE TRIGGER apply_peer_offer AFTER INSERT ON peer_offer_source BEGIN
 INSERT INTO offer(case_id,revision,price_pence,status) VALUES(NEW.case_id,NEW.revision,NEW.price_pence,'proposed');
END;
`,
  );
  const fields = {
    case_id: "text",
    revision: "integer",
    price_pence: "integer",
    proposal_id: "text",
  };
  const names = Object.keys(fields);
  const outputs = receiptOnly ? ["proposal_id"] : names;
  recordInstaller(stage, records, "peer_offer_source", "proposal_id", fields)(
    receiptOnly ? "record_buyer_offer" : linkedProposalRoute,
    names,
    outputs,
    [
      [
        "write",
        `INSERT INTO peer_offer_source SELECT ?1,?2,?3,?4 FROM active_deal d WHERE d.case_id=?1 AND d.revision=?2-1 AND ?3 BETWEEN 1 AND 100000000000 AND ?3<>d.price_pence AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=?1 AND e.event IN ('withdrawn','exchanged')) AND NOT EXISTS(SELECT 1 FROM offer o WHERE o.case_id=?1 AND o.revision>=?2) ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT ${outputs} FROM peer_offer_source WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND proposal_id=?4`,
      ],
    ],
    "offer_source",
  );
}
