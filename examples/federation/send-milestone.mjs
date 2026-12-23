// Only the assigned estate firm's public milestone is disclosed.
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";
import { read, sha } from "../travel/runtime.mjs";
import { connectPeer } from "./peer-client.mjs";
import { verifiedMilestone } from "./verified-milestone.mjs";
import { milestonePeer } from "./milestone-receipt.mjs";
export async function sendMilestone(
  coordinator,
  proposal,
  phase,
  execution,
  connection,
) {
  const state = verifiedMilestone(coordinator, proposal, phase, execution);
  if (!state.proposal_id)
    throw Error("This intake has no verified originating buyer execution");
  const config = read(connection);
  if (
    config.origin !== "http://" + milestonePeer.address ||
    config.recipient !== "willow-estate-firm"
  )
    throw Error("Wrong milestone recipient");
  const schema = "fastgentic.sale-milestone@1",
    resource = state.case_id;
  const payload = {
    revision: state.revision,
    price_pence: state.price_pence,
    proposal_id: state.proposal_id,
    day: state.due_day,
    phase,
  };
  const id = sha(
    JSON.stringify([
      schema,
      config.recipient,
      resource,
      ...Object.values(payload),
    ]),
  );
  const send = await connectPeer(connection);
  const result = await send(id, schema, resource, payload, Date.now() + 60000);
  if (result.status === "denied")
    throw Error("Estate firm declined this milestone");
  const expected = {
    status: "accepted",
    case_id: resource,
    ...payload,
    milestone_id: id,
  };
  if (
    Object.keys(result).length !== Object.keys(expected).length ||
    !Object.entries(expected).every(([k, v]) => result[k] === v)
  )
    throw Error("Unmatched estate milestone receipt");
  return result;
}
standaloneCommand: if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [dir, proposal, phase, execution, connection] = process.argv.slice(2);
  if (!connection)
    throw Error(
      "Supply COORDINATOR INTAKE_EXECUTION exchanged|completed PHASE_EXECUTION ESTATE_CONNECTION",
    );
  console.log(
    JSON.stringify(
      await sendMilestone(
        resolve(dir),
        proposal,
        phase,
        execution,
        resolve(connection),
      ),
    ),
  );
}
