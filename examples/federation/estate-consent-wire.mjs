// Transport conformance on an isolated circulated offer. Synthetic peer decisions exercise the receiver.
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { host } from "../house-buying/deploy.mjs";
import { connectPeer } from "./peer-client.mjs";
import { decisionPeers } from "./estate-consent.mjs";
if (!process.argv[2])
  throw Error("Supply a freshly circulated estate workspace");
const estate = resolve(process.argv[2]),
  firm = join(estate, "estatefirm");
const db = new DatabaseSync(join(firm, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  const r = db
    .prepare(
      "SELECT r.* FROM proposal_receipt r JOIN offer_circulation c USING(case_id,revision,price_pence) JOIN offer o USING(case_id,revision,price_pence) WHERE o.status='proposed'",
    )
    .get();
  assert.ok(r, "Circulate a fresh peer proposal first");
  const { case_id, ...terms } = r;
  const wire = {};
  for (const { role, address } of decisionPeers) {
    const route = role + "_consent";
    const listen = () =>
      host(firm, "run", route, route, "adapter.a2a@1", { listen: address });
    const [client] = await Promise.all([
      connectPeer(join(estate, route + ".json")),
      listen(),
    ]);
    wire[role] = async (key, data) => {
      const [result, worker] = await Promise.allSettled([
        client(
          key,
          "fastgentic.price-decision@1",
          case_id,
          data,
          Date.now() + 60000,
        ),
        listen(),
      ]);
      if (worker.status === "rejected") throw worker.reason;
      if (result.status === "rejected") {
        assert.ok(
          worker.value.status === "completed" ||
            (worker.value.status === "waiting" &&
              worker.value.failure === "unknown-effect"),
          JSON.stringify(worker.value),
        );
        throw result.reason;
      }
      assert.equal(worker.value.status, "completed");
      return result.value;
    };
  }
  const status = () =>
    db
      .prepare("SELECT status FROM offer WHERE case_id=? AND revision=?")
      .get(case_id, r.revision).status;
  const accept = { ...terms, decision: "accept" };
  await assert.rejects(
    wire.buyer("injected-role", { ...accept, role: "seller" }),
    /Invocation failed|Invalid parameters/,
  );
  const buyer = await wire.buyer("test-buyer-vote", accept);
  assert.deepEqual(buyer, {
    case_id,
    ...accept,
    decision_id: "test-buyer-vote",
  });
  assert.equal(status(), "proposed");
  await assert.rejects(
    wire.seller("test-buyer-vote", accept),
    /Invocation failed/,
  );
  await assert.rejects(
    wire.seller("wrong-price", {
      ...accept,
      price_pence: accept.price_pence + 1,
    }),
    /Invocation failed/,
  );
  const seller = await wire.seller("test-seller-vote", accept);
  assert.equal(seller.decision_id, "test-seller-vote");
  assert.equal(status(), "accepted");
  assert.deepEqual(await wire.buyer("test-buyer-vote", accept), buyer);
  assert.equal(
    db.prepare("SELECT count(*) n FROM peer_price_decision").get().n,
    2,
  );
  console.log(
    "Independent buyer and seller A2A credentials delivered two synthetic consent messages against circulated revision",
    r.revision,
    "at",
    r.price_pence,
    "pence. One decision left it proposed; agreement required two. Forged role, copied receipt ID and changed price rejected; replay returned the original receipt.",
  );
} finally {
  db.close();
}
