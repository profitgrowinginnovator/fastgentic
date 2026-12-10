import { authorisedSellerResponse } from "./authorised-seller-response.mjs";
import { connectPeer } from "./peer-client.mjs";

const [seller, approval, connection] = process.argv.slice(2);
if (!connection || !/^local-[0-9]+-[0-9]+$/.test(approval))
  throw Error(
    "Supply SELLER_FIRM_WORKSPACE AUTHORISATION_EXECUTION PRIVATE_BUYER_CONNECTION",
  );
const { resource, payload, expires, acknowledge } =
  await authorisedSellerResponse(seller, approval);
const send = await connectPeer(connection);
const receipt = await send(
  approval,
  "fastgentic.authorised-evidence@1",
  resource,
  payload,
  expires,
);
if (
  receipt.case_id !== resource ||
  receipt.response_id !== approval ||
  !Object.entries(payload).every(([key, v]) => receipt[key] === v)
)
  throw Error("Buyer receipt does not match the authorised seller response");
await acknowledge();
console.log(
  JSON.stringify({
    case_id: resource,
    subject: payload.subject,
    revision: receipt.revision,
    response_id: approval,
    evidence: receipt.evidence,
  }),
);
