import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { host } from "../conveyancing/coordinator/session.mjs";
import { transfer } from "../conveyancing/portal/proposal-delivery.mjs";

export function deliverLinkedProposal(buyer, coordinator, proposal) {
  return transfer(
    buyer,
    coordinator,
    proposal,
    async (terms, verifiedSource) => {
      const input = { ...terms, proposal_id: verifiedSource };
      const route = "receive_linked_proposal";
      const reply = await host(
        coordinator,
        "run",
        "buyerfirm",
        route,
        "coordinator." + route + "@1",
        input,
      );
      if (reply.status !== "completed")
        throw Error("Signed coordinator declined the correlated proposal");
      const receipt = JSON.parse(reply.output_json);
      if (
        Object.keys(receipt).length !== 4 ||
        !Object.entries(input).every(([k, v]) => receipt[k] === v)
      )
        throw Error("Coordinator returned a different proposal receipt");
      return receipt;
    },
  );
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [buyer, coordinator, proposal] = process.argv.slice(2);
  if (!proposal)
    throw Error(
      "Supply BUYER_FUNDING_WORKSPACE COORDINATOR PROPOSAL_EXECUTION",
    );
  console.log(
    JSON.stringify(
      await deliverLinkedProposal(
        resolve(buyer),
        resolve(coordinator),
        proposal,
      ),
    ),
  );
}
