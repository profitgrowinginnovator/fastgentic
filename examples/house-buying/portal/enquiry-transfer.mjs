import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { pairEnquiry, transferEnquiry } from "./enquiry-delivery.mjs";
export { pairEnquiry, transferEnquiry };

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [action, buyer, seller, task] = process.argv.slice(2);
  if (!buyer || !seller || !["pair", "send"].includes(action))
    throw Error(
      "Usage: node enquiry-transfer.mjs pair|send BUYER_LEGAL_DIR SELLER_FIRM_DIR [REVIEW_EXECUTION]",
    );
  if (action === "pair") {
    pairEnquiry(buyer, seller);
    console.log("Seller inbox paired with the buyer firm");
  } else console.log(await transferEnquiry(buyer, seller, task));
}
