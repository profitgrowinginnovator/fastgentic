// Send only the current proposed terms and their durable source execution reference.
import { currentBuyerProposal } from "../house-buying/portal/proposal-delivery.mjs";
import { connectPeer } from "./peer-client.mjs";
const [buyer, execution, connection] = process.argv.slice(2);
if (!connection)
  throw Error(
    "Supply BUYER_FUNDING_WORKSPACE PROPOSAL_EXECUTION PRIVATE_ESTATE_CONNECTION",
  );
const row = currentBuyerProposal(buyer, execution);
const send = await connectPeer(connection);
const result = await send(
  execution,
  "fastgentic.proposed-price@1",
  row.case_id,
  { revision: row.revision, price_pence: row.price_pence },
  Date.now() + 300000,
);
if (
  result.case_id !== row.case_id ||
  result.revision !== row.revision ||
  result.price_pence !== row.price_pence ||
  result.proposal_id !== execution
)
  throw Error("Estate receipt does not match the buyer proposal");
console.log(JSON.stringify(result));
