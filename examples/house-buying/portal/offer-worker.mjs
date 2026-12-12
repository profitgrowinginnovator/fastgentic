import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import { advance, open } from "../coordinator/session.mjs";
import { processOffer } from "./process-offer.mjs";
export { processOffer };

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [dir, ref] = process.argv.slice(2);
  if (!dir || !ref)
    throw Error(
      "Usage: node offer-worker.mjs COORDINATOR_DIR EXECUTION_ID|--open",
    );
  let id = ref;
  if (ref === "--open") {
    const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
      readOnly: true,
    });
    let offer;
    try {
      offer = db
        .prepare(
          "SELECT case_id,revision,price_pence FROM offer WHERE case_id=? AND status='proposed'",
        )
        .get("FG-CONV-001");
    } finally {
      db.close();
    }
    if (!offer)
      throw Error(
        "First deliver the buyer firm's signed proposal to this case",
      );
    const r = await advance(dir, await open(dir, offer));
    if (r.status !== "waiting") throw Error("Could not open a price decision");
    id = r.execution;
  }
  console.log("Offer execution", id);
  const until = Date.now() + 3600000;
  while (Date.now() < until) {
    const state = await processOffer(dir, id);
    if (!["waiting", "runnable"].includes(state.status)) {
      console.log("Offer", state.status);
      break;
    }
    await delay(state.status === "waiting" ? 1000 : 0);
  }
}
