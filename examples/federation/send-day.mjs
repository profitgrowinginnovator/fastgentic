import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { clientRoles } from "./client-terms.mjs";
import { datePeers } from "./date-consent.mjs";
import { authorisedOutput, query } from "./price-delivery.mjs";
import { connectPeer } from "./peer-client.mjs";
import { read, sha } from "../travel/runtime.mjs";
export async function sendDay(firm, role, execution, connection) {
  const peer = datePeers.find((p) => p.role === role);
  if (!peer) throw Error("Choose buyer or seller");
  const input = authorisedOutput(
    firm,
    execution,
    "share_completion_day",
    clientRoles[role].application,
    role,
  );
  const row = query(
    join(firm, "sql/business.sqlite"),
    `SELECT t.case_id,t.revision,t.proposal_id,d.sequence,d.day FROM client_terms t
    JOIN client_instruction i USING(case_id,revision) JOIN client_date d USING(case_id,revision)
    WHERE t.case_id=? AND t.revision=? AND t.proposal_id=? AND d.sequence=? AND d.day=? AND i.decision='accept'
    AND d.sequence=(SELECT max(sequence) FROM client_date WHERE case_id=t.case_id AND revision=t.revision)
    AND t.revision=(SELECT max(revision) FROM client_terms WHERE case_id=t.case_id)`,
    input.case_id,
    input.revision,
    input.proposal_id,
    input.sequence,
    input.day,
  );
  if (!row) throw Error("No matching date instruction for the current offer");
  const config = read(connection);
  if (
    config.recipient !== "willow-estate-firm" ||
    config.origin !== "http://" + peer.address
  )
    throw Error("Wrong date disclosure recipient");
  const { case_id, ...payload } = row;
  const schema = "fastgentic.completion-day@1";
  const key = sha(
    JSON.stringify([
      schema,
      role,
      config.recipient,
      case_id,
      row.revision,
      row.proposal_id,
      row.sequence,
      row.day,
    ]),
  );
  const send = await connectPeer(connection);
  const result = await send(key, schema, case_id, payload, Date.now() + 300000);
  if (
    result.date_id !== key ||
    !Object.entries(row).every(([k, v]) => result[k] === v) ||
    Object.keys(result).length !== 6
  )
    throw Error("Unmatched date receipt");
  return result;
}
standaloneCommand: if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [firm, role, execution, connection] = process.argv.slice(2);
  if (!connection)
    throw Error("Supply FIRM buyer|seller EXECUTION ESTATE_CONNECTION");
  console.log(JSON.stringify(await sendDay(firm, role, execution, connection)));
}
