import { isExecutionId } from "../house-buying/coordinator/execution-id.mjs";
import { proposalRoute } from "./linked-proposal.mjs";
// Inspect a coordinator's own transaction. No authority is transferred by this inspection.
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { read } from "../travel/runtime.mjs";
import { authorisedOutput, query } from "./price-delivery.mjs";

export function verifiedMilestone(firm, proposal, phase, execution) {
  if (!isExecutionId(proposal) || !isExecutionId(execution))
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
    JOIN settlement r USING(case_id,revision)
    WHERE d.case_id=? AND d.revision=? AND e.event=? AND e.evidence=?
    AND (SELECT count(*) FROM participant WHERE case_id=d.case_id)=2
    AND (SELECT count(*) FROM shared_fact f WHERE f.case_id=d.case_id AND f.revision=d.revision AND f.kind IN ('buyer_legal','seller_legal'))=2`,
    receipt.case_id,
    receipt.revision,
    phase,
    receipt.evidence,
  );
  if (!row || receipt.event !== phase)
    throw Error("No matching current milestone");
  const intakeRoute = proposalRoute(read(join(firm, "deployment.json")).routes);
  const linked = intakeRoute !== "receive_proposal";
  const terms = authorisedOutput(
    firm,
    proposal,
    intakeRoute,
    "coordinator",
    "buyerfirm",
  );
  if (
    intakeRoute !== "record_buyer_offer" &&
    !["case_id", "revision", "price_pence"].every((k) => terms[k] === row[k])
  )
    throw Error("The coordinator proposal does not match this milestone");
  if (linked) {
    const source = query(
      db,
      "SELECT proposal_id FROM peer_offer_source WHERE case_id=? AND revision=? AND price_pence=?",
      row.case_id,
      row.revision,
      row.price_pence,
    );
    if (!source || source.proposal_id !== terms.proposal_id)
      throw Error("No matching signed buyer proposal");
    return {
      ...row,
      proposal_id: source.proposal_id,
      coordinator_proposal_execution: proposal,
      phase,
      execution,
    };
  }
  return { ...row, coordinator_proposal_execution: proposal, phase, execution };
}
standaloneCommand: if (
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
