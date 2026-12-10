import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { pair, transfer } from "./proposal-delivery.mjs";
export { pair, transfer };

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [action, buyer, coordinator, execution] = process.argv.slice(2);
  if (!buyer || !coordinator || !["pair", "send"].includes(action))
    throw Error(
      "Usage: node proposal-transfer.mjs pair|send BUYER_FIRM_DIR COORDINATOR_DIR [PROPOSAL_EXECUTION]",
    );
  if (action === "pair") {
    pair(buyer, coordinator);
    console.log("Buyer-firm verification key provisioned");
  } else console.log(await transfer(buyer, coordinator, execution));
}
