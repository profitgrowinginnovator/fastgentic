import { connectPeer } from "./peer-client.mjs";
import { approvedReviewEnquiries } from "../house-buying/portal/enquiry-delivery.mjs";
const [buyer, task, connection] = process.argv.slice(2);
if (!connection)
  throw Error(
    "Usage: node buyer-enquiry.mjs BUYER_WORKSPACE REVIEW_EXECUTION PRIVATE_SELLER_CONNECTION",
  );
const { case_id, enquiries, deadline } = approvedReviewEnquiries(buyer, task);
const send = await connectPeer(connection);
for (const { subject, question } of enquiries) {
  const payload = {
    subject,
    question_text: question,
    review_task: task,
    deadline,
  };
  const receipt = await send(
    task + "-" + subject,
    "fastgentic.enquiry@1",
    case_id,
    payload,
    Math.min(deadline, Date.now() + 300000),
  );
  if (
    receipt?.case_id !== case_id ||
    !Number.isSafeInteger(receipt.revision) ||
    receipt.revision < 1 ||
    !Object.entries(payload).every(([k, v]) => receipt[k] === v)
  )
    throw Error("Seller receipt did not acknowledge the approved review");
  console.log(
    JSON.stringify({
      case_id,
      subject,
      review_task: task,
      revision: receipt.revision,
    }),
  );
}
