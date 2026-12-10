// Inspect a coordinator's own transaction. No authority is transferred by this inspection.
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { authorisedOutput, query } from "./price-delivery.mjs";

export function verifiedMilestone(firm, proposal, phase, execution) {
  if (!/^local-\d+-\d+$/.test(proposal) || !/^local-\d+-\d+$/.test(execution))
    throw Error("Supply durable proposal and milestone execution IDs");
  const route = new Map([
    ["exchanged", "exchange"],
    ["completed", "complete"],
  ]).get(phase);
  if (!route) throw Error("Choose exchanged or completed");
  const receipt = authorisedOutput(
    firm,
    execution,
    route,
    "coordinator",
    "coordinator",
  );
  const db = join(firm, "sql/business.sqlite");
  const row = query(
    db,
    `SELECT d.case_id,d.revision,d.price_pence,c.due_day FROM active_deal d
    JOIN completion_calendar c USING(case_id,revision) JOIN completion_event e USING(case_id,revision)
    JOIN exchange_ready r USING(case_id,revision)
    WHERE d.case_id=? AND d.revision=? AND e.event=? AND e.evidence=?`,
    receipt.case_id,
    receipt.revision,
    phase,
    receipt.evidence,
  );
  if (!row || receipt.event !== phase)
    throw Error("No matching current milestone");
  const terms = authorisedOutput(
    firm,
    proposal,
    "receive_proposal",
    "coordinator",
    "buyerfirm",
  );
  if (!["case_id", "revision", "price_pence"].every((k) => terms[k] === row[k]))
    throw Error("The coordinator proposal does not match this milestone");
  return { ...row, coordinator_proposal_execution: proposal, phase, execution };
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [firm, proposal, phase, execution] = process.argv.slice(2);
  if (!execution)
    throw Error(
      "Supply COORDINATOR PROPOSAL_ID exchanged|completed EXECUTION_ID",
    );
  console.log(
    JSON.stringify(
      verifiedMilestone(resolve(firm), proposal, phase, execution),
    ),
  );
}
