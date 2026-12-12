import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { host } from "../house-buying/coordinator/session.mjs";
import { transfer } from "../house-buying/portal/proposal-delivery.mjs";

import { read } from "../travel/runtime.mjs";
import { linkedProposalRoute, proposalRoute } from "./linked-proposal.mjs";

export function deliverLinkedProposal(buyer, coordinator, proposal) {
  const route = proposalRoute(
    read(join(coordinator, "deployment.json")).routes,
  );
  if (route !== linkedProposalRoute && route !== "record_buyer_offer")
    throw Error("Coordinator has no linked buyer proposal contract");
  return transfer(
    buyer,
    coordinator,
    proposal,
    async (terms, verifiedSource) => {
      const input = { ...terms, proposal_id: verifiedSource };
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
      const expected =
        route === linkedProposalRoute ? input : { proposal_id: verifiedSource };
      if (
        Object.keys(receipt).length !== Object.keys(expected).length ||
        !Object.entries(expected).every(([k, v]) => receipt[k] === v)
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
