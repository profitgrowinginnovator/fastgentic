// Trusted local dispatcher for queued, independently signed price instructions.
import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import { advance, deliver, host, open } from "../coordinator/session.mjs";

export async function processOffer(dir, id) {
  if (!/^local-[0-9]+-[0-9]+$/.test(id))
    throw Error("Invalid coordinator execution");
  const store = new DatabaseSync(join(dir, "state/executions.sqlite"), {
    readOnly: true,
  });
  const business = new DatabaseSync(join(dir, "sql/business.sqlite"));
  try {
    const row = store
      .prepare("SELECT record FROM executions WHERE id=?")
      .get(id);
    if (!row) throw Error("Offer execution missing");
    const record = JSON.parse(row.record);
    if (
      record.route !== "agree" ||
      record.tenant !== "local" ||
      record.actor !== "coordinator"
    )
      throw Error("Expected an owned coordinator agreement");
    // A committed event can outlive the worker that sent it. Reconcile the authoritative producer and revision.
    const pending = business
      .prepare(
        "SELECT r.event_id,r.revision,q.role FROM offer_response r JOIN offer_request q USING(execution,revision) WHERE r.execution=? AND r.outcome IS NULL AND r.revision<? ORDER BY r.revision LIMIT 32",
      )
      .all(id, record.revision);
    const savedEvent = store.prepare(
      "SELECT body FROM events WHERE tenant=? AND event_id=?",
    );
    const finish = business.prepare(
      "UPDATE offer_response SET outcome=? WHERE event_id=? AND outcome IS NULL",
    );
    for (const r of pending) {
      const entry = savedEvent.get(record.tenant, r.event_id);
      const e = entry && JSON.parse(entry.body);
      const accepted =
        e?.execution === id &&
        e.expected_revision === r.revision &&
        e.producer === { buyer: "sarah", seller: "james" }[r.role] &&
        e.subscription === r.role + "_acceptance";
      finish.run(accepted ? "delivered" : "rejected", r.event_id);
    }
    business
      .prepare(
        "UPDATE offer_request SET closed=1 WHERE execution=? AND revision<? AND closed=0",
      )
      .run(id, record.revision);
    if (record.status === "runnable")
      return advance(dir, await host(dir, "resume", "engine", id));
    if (record.status !== "waiting")
      return {
        execution: id,
        status: record.status,
        revision: record.revision,
      };
    const role = { buyer_acceptance: "buyer", seller_acceptance: "seller" }[
      record.subscription
    ];
    const expiry = store
      .prepare(
        "SELECT due FROM timers WHERE tenant=? AND execution=? AND revision=?",
      )
      .get(record.tenant, id, record.revision)?.due;
    if (!role || !Number.isSafeInteger(expiry) || expiry <= Date.now())
      throw Error("No active price decision");
    const terms = JSON.parse(record.input_json);
    const request = {
      execution: id,
      revision: record.revision,
      role,
      case_id: terms.case_id,
      offer_revision: terms.revision,
      price_pence: terms.price_pence,
      expires: expiry,
    };
    const exists = business
      .prepare(
        "SELECT 1 FROM offer_request WHERE execution=? AND revision=? AND closed=0",
      )
      .get(id, record.revision);
    if (!exists) {
      const r = await host(
        dir,
        "run",
        "offer_dispatch",
        "publish_offer_request",
        "coordinator.publish_offer_request@1",
        request,
      );
      if (r.status !== "completed")
        throw Error("Could not publish authoritative offer request");
    }
    const queued = business
      .prepare(
        "SELECT event_id,envelope FROM offer_response WHERE execution=? AND revision=? AND outcome IS NULL ORDER BY rowid LIMIT 4",
      )
      .all(id, record.revision);
    for (const entry of queued) {
      try {
        let v;
        try {
          v = JSON.parse(entry.envelope);
        } catch {
          throw Error("Invalid decision");
        }
        if (
          v?.role !== role ||
          v.execution !== id ||
          v.revision !== record.revision ||
          v.event_id !== entry.event_id ||
          !Number.isSafeInteger(v.expires) ||
          v.expires > expiry
        )
          throw Error("Invalid decision");
        await deliver(dir, v);
      } catch (e) {
        if (
          ![
            "Invalid decision",
            "Unauthorised decision",
            "Offer mismatch",
            "Conflicting signed event",
          ].includes(e.message)
        )
          throw e;
        business
          .prepare(
            "UPDATE offer_response SET outcome='rejected' WHERE event_id=? AND outcome IS NULL",
          )
          .run(entry.event_id);
        continue;
      }
      return {
        execution: id,
        status: "runnable",
        revision: record.revision + 1,
      };
    }
    return {
      execution: id,
      status: "waiting",
      revision: record.revision,
      subscription: record.subscription,
    };
  } finally {
    business.close();
    store.close();
  }
}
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
