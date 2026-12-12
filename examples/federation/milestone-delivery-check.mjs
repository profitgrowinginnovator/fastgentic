// Restart the listener and sender for each phase; duplicate delivery must converge.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { host } from "../house-buying/deploy.mjs";
import { sendMilestone } from "./send-milestone.mjs";
import { milestonePeer } from "./milestone-receipt.mjs";
import { query } from "./price-delivery.mjs";
const [src, intake, exchange, complete, target] = process.argv.slice(2);
if (!target)
  throw Error(
    "Supply COORDINATOR INTAKE_EXECUTION EXCHANGE_EXECUTION COMPLETION_EXECUTION ESTATE_WORKSPACE",
  );
const coordinator = resolve(src),
  estate = resolve(target),
  firm = join(estate, "estatefirm");
async function deliver(phase, id) {
  const requests = async () => {
    for (let i = 0; i < 2; i++)
      assert.equal(
        (
          await host(
            firm,
            "run",
            milestonePeer.route,
            milestonePeer.route,
            "adapter.a2a@1",
            { listen: milestonePeer.address },
          )
        ).status,
        "completed",
      );
  };
  const [result, listener] = await Promise.allSettled([
    sendMilestone(
      coordinator,
      intake,
      phase,
      id,
      join(estate, milestonePeer.route + ".json"),
    ),
    requests(),
  ]);
  if (listener.status === "rejected") throw listener.reason;
  if (result.status === "rejected") throw result.reason;
  return result.value;
}
const db = join(firm, "sql/business.sqlite");
const count = () => query(db, "SELECT count(*) n FROM peer_milestone").n;
assert.equal(count(), 0);
await assert.rejects(
  deliver("completed", complete),
  /Estate firm declined this milestone/,
);
assert.equal(count(), 0);
for (const [phase, id, n] of [
  ["exchanged", exchange, 1],
  ["completed", complete, 2],
]) {
  const receipt = await deliver(phase, id);
  assert.deepEqual(await deliver(phase, id), receipt);
  assert.equal(count(), n);
  console.log(JSON.stringify(receipt));
}
console.log(
  "Replacement listeners acknowledged the two authorised milestones once each. Early completion was refused.",
);
