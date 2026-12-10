// The peer receives only approved questions. All review and identity checks run at the buyer firm.
import { SendMessageRequest, Message } from "@a2a-js/sdk";
import {
  ClientFactory,
  DefaultAgentCardResolver,
  JsonRpcTransportFactory,
} from "@a2a-js/sdk/client";
import { readFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { approvedReviewEnquiries } from "../conveyancing/portal/enquiry-delivery.mjs";
const [buyer, task, connection] = process.argv.slice(2);
if (!connection)
  throw Error(
    "Usage: node buyer-enquiry.mjs BUYER_WORKSPACE REVIEW_EXECUTION PRIVATE_SELLER_CONNECTION",
  );
const { origin, token, recipient } = JSON.parse(readFileSync(connection));
const address = new URL(origin);
if (
  address.origin !== origin ||
  address.hostname !== "127.0.0.1" ||
  address.protocol !== "http:" ||
  !/^[a-f0-9]{64}$/.test(token) ||
  !recipient
)
  throw Error("Invalid local peer configuration");
const { case_id, enquiries, deadline } = approvedReviewEnquiries(buyer, task);
async function fetchImpl(url, init) {
  if (new URL(url).origin !== origin) throw Error("Unapproved peer address");
  const headers = new Headers(init?.headers);
  headers.set("Authorization", "Bearer " + token);
  const signal = AbortSignal.timeout(45000);
  while (!signal.aborted) {
    try {
      return await fetch(url, { ...init, headers, redirect: "error", signal });
    } catch (error) {
      // No connection means no request reached the destination. Never replay a dropped response.
      if (error.cause?.code !== "ECONNREFUSED") throw error;
      await delay(100, undefined, { signal });
    }
  }
  throw Error("Seller listener unavailable");
}
const factory = new ClientFactory({
  transports: [new JsonRpcTransportFactory({ fetchImpl })],
  cardResolver: new DefaultAgentCardResolver({ fetchImpl }),
});
const client = await factory.createFromUrl(origin);
for (const { subject, question } of enquiries) {
  const payload = {
    subject,
    question_text: question,
    review_task: task,
    deadline,
  };
  const response = await client.sendMessage(
    SendMessageRequest.fromJSON({
      message: {
        messageId: task + "-" + subject,
        role: "ROLE_USER",
        parts: [
          {
            data: {
              schema: "fastgentic.enquiry@1",
              recipient,
              resource: case_id,
              expires_ms: Math.min(deadline, Date.now() + 300000),
              payload,
            },
          },
        ],
      },
    }),
  );
  const receipt = Message.toJSON(response).parts?.[0]?.data;
  if (
    receipt?.case_id !== case_id ||
    receipt.revision !== 1 ||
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
