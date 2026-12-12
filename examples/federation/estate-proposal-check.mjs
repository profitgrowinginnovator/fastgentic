import { preparedAddress } from "../demo-endpoint.mjs";
// The sender verifies only its own records. The estate agent owns a separate price projection.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { currentBuyerProposal } from "../house-buying/portal/proposal-delivery.mjs";
import { host } from "../house-buying/deploy.mjs";
import { connectPeer } from "./peer-client.mjs";
const [buyer, id, estate, mode] = process.argv.slice(2);
if (!estate || (mode && mode !== "--deliver"))
  throw Error(
    "Supply BUYER_FUNDING_WORKSPACE PROPOSAL_EXECUTION ESTATE_WORKSPACE",
  );
const row = currentBuyerProposal(buyer, id);
const receive = () =>
  host(join(estate, "estatefirm"), "run", "a2a_peer", "a2a", "adapter.a2a@1", {
    listen: preparedAddress("127.0.0.1:49541"),
  });
const [send] = await Promise.all([
  connectPeer(join(estate, "buyer-peer.json")),
  receive(),
]);
const payload = { price_pence: row.price_pence, revision: row.revision };
const deliver = async (key, data) => {
  const [result, worker] = await Promise.allSettled([
    send(
      key,
      "fastgentic.proposed-price@1",
      row.case_id,
      data,
      Date.now() + 60000,
    ),
    receive(),
  ]);
  if (worker.status === "rejected") throw worker.reason;
  assert.equal(worker.value.status, "completed");
  if (result.status === "rejected") throw result.reason;
  return result.value;
};
if (mode === "--deliver") {
  const receipt = await deliver(id, payload);
  assert.deepEqual(receipt, {
    case_id: row.case_id,
    ...payload,
    proposal_id: id,
  });
  console.log("Estate acknowledged the originating buyer proposal.");
} else {
  await assert.rejects(deliver(id, { ...payload, revision: row.revision + 1 }));
  await assert.rejects(deliver(id, { ...payload, status: "accepted" }));
  const receipt = await deliver(id, payload);
  assert.deepEqual(receipt, {
    case_id: row.case_id,
    ...payload,
    proposal_id: id,
  });
  assert.deepEqual(await deliver(id, payload), receipt);
  await assert.rejects(
    deliver(id, { ...payload, price_pence: payload.price_pence - 1 }),
  );
  await assert.rejects(deliver("replacement-id", payload));
  const db = new DatabaseSync(join(estate, "estatefirm/sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db.prepare("SELECT count(*) n FROM proposal_receipt").get().n,
      1,
    );
    const offer = db
      .prepare(
        "SELECT status,price_pence FROM offer WHERE case_id=? AND revision=?",
      )
      .get(row.case_id, row.revision);
    assert.equal(offer.status, "proposed");
    assert.equal(offer.price_pence, row.price_pence);
    assert.equal(
      db.prepare("SELECT count(*) n FROM offer_circulation").get().n,
      0,
    );
    console.log(
      "Buyer proposal",
      id,
      "received by independent estate firm at revision",
      row.revision,
      "for",
      row.price_pence,
      "pence; one proposal receipt, zero circulations, zero client acceptances.",
    );
  } finally {
    db.close();
  }
}
