// A bounded local carrier: source helpers verify completed human operations before disclosure.
import { deliveryOwner } from "../parent-delivery.mjs";
import { join, resolve } from "node:path";
import { randomUUID } from "node:crypto";
import { rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { native, read, write, release } from "../travel/runtime.mjs";
import { sendPrice } from "../federation/price-delivery.mjs";
import { sendDay } from "../federation/send-day.mjs";
import { sendMilestone } from "../federation/send-milestone.mjs";
import { clientRoles } from "../federation/client-terms.mjs";
import { decisionPeers } from "../federation/estate-consent.mjs";
import { datePeers } from "../federation/date-consent.mjs";
import { milestonePeer } from "../federation/milestone-receipt.mjs";
import { relayReadiness } from "../federation/relay-readiness.mjs";
import { approvedReviewEnquiries } from "../house-buying/portal/enquiry-delivery.mjs";
import { currentBuyerProposal } from "../house-buying/portal/proposal-delivery.mjs";
import { connectPeer } from "../federation/peer-client.mjs";

export async function carry(root, kind, role, id, extra) {
  const roles = {
    enquiry: ["seller"],
    proposal: ["buyer"],
    circulate: ["buyer", "seller"],
    decide: ["buyer", "seller"],
    day: ["buyer", "seller"],
    readiness: ["buyer", "seller"],
    milestone: ["exchanged", "completed"],
  };
  if (!Object.hasOwn(roles, kind) || !roles[kind].includes(role))
    throw Error("Unknown fixed transport operation");
  root = resolve(root);
  const office = (r) => join(root, r === "buyer" ? "funding" : "seller");
  const firm = (r) => join(office(r), clientRoles[r].application);
  const estate = join(root, "portfolio"),
    target = join(estate, "estatefirm");
  async function wire(destination, identity, route, address, count, send) {
    const controller = new AbortController();
    const input = join(destination, randomUUID() + ".json");
    write(input, { listen: address });
    const receive = async () => {
      for (let n = 0; n < count; n++) {
        const owner = deliveryOwner(destination);
        if (owner) {
          await owner(identity, route, { listen: address }, JSON.stringify([kind, role, id, n]));
          continue;
        }
        const result = await native(
          join(release(), "fastgentic-host"),
          [
            "run",
            join(destination, "deployment.json"),
            identity,
            route,
            "adapter.a2a@1",
            input,
          ],
          { signal: controller.signal, timeout: 110000 },
        );
        if (result.status !== "completed")
          throw Error("Signed receiver did not complete: " + JSON.stringify({status:result.status,failure:result.failure,code:result.code,fields:Object.keys(result)}));
      }
    };
    try {
      const receiver = receive();
      const sender = Promise.resolve().then(send);
      try {
        return (await Promise.all([sender, receiver]))[0];
      } finally {
        controller.abort();
        await Promise.allSettled([sender, receiver]);
      }
    } finally {
      rmSync(input, { force: true });
    }
  }
  if (kind === "enquiry") {
    const source = join(root, "legal/buyerlegal");
    const { case_id, enquiries, deadline } = approvedReviewEnquiries(
      source,
      id,
    );
    const profile = read(join(firm("seller"), "deployment.json"));
    const address = profile.identities.a2a_peer.scopes
      .find((s) => s.startsWith("tcp:listen:"))
      .slice(11);
    return wire(
      firm("seller"),
      "a2a_peer",
      "a2a",
      address,
      enquiries.length + 1,
      async () => {
        const send = await connectPeer(
          join(office("seller"), "buyer-peer.json"),
        );
        for (const { subject, question } of enquiries) {
          const payload = {
            subject,
            question_text: question,
            review_task: id,
            deadline,
          };
          const receipt = await send(
            id + "-" + subject,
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
            throw Error("Enquiry receipt mismatch");
        }
      },
    );
  }
  if (kind === "proposal") {
    const row = currentBuyerProposal(firm("buyer"), id);
    const connection = join(estate, "buyer-peer.json");
    return wire(
      target,
      "a2a_peer",
      "a2a",
      new URL(read(connection).origin).host,
      2,
      async () => {
        const send = await connectPeer(connection);
        const receipt = await send(
          id,
          "fastgentic.proposed-price@1",
          row.case_id,
          { revision: row.revision, price_pence: row.price_pence },
          Date.now() + 60000,
        );
        if (
          receipt?.proposal_id !== id ||
          receipt.case_id !== row.case_id ||
          receipt.revision !== row.revision ||
          receipt.price_pence !== row.price_pence
        )
          throw Error("Proposal receipt mismatch");
      },
    );
  }
  if (kind === "circulate")
    return wire(
      firm(role),
      "estate_circulation",
      "estate_circulation",
      clientRoles[role].address,
      2,
      () =>
        sendPrice(
          target,
          role,
          "circulate",
          id,
          join(office(role), "estate-circulation.json"),
        ),
    );
  if (kind === "decide" || kind === "day") {
    const day = kind === "day",
      route = role + (day ? "_calendar" : "_consent");
    const address = (day ? datePeers : decisionPeers).find(
      (p) => p.role === role,
    ).address;
    return wire(target, route, route, address, 2, () =>
      day
        ? sendDay(firm(role), role, id, join(estate, route + ".json"))
        : sendPrice(
            firm(role),
            role,
            "decide",
            id,
            join(estate, route + ".json"),
          ),
    );
  }
  if (kind === "readiness") {
    const proof = read(
      join(root, "instructions", role + "-exchange-authority.json"),
    ).peer_readiness;
    const peer = role === "buyer" ? "seller" : "buyer";
    const receipt = await relayReadiness(office(peer), peer, proof);
    write(join(root, "instructions", role + "-peer-ack.json"), receipt);
    return;
  }
  if (kind === "milestone")
    return wire(
      target,
      milestonePeer.route,
      milestonePeer.route,
      milestonePeer.address,
      2,
      () =>
        sendMilestone(
          join(root, "sale/coordinator"),
          extra,
          role,
          id,
          join(estate, milestonePeer.route + ".json"),
        ),
    );
  throw Error("Unknown fixed transport operation");
}
standaloneCommand: if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  await carry(...process.argv.slice(2));
  console.log("Verified transport receipt.");
}
