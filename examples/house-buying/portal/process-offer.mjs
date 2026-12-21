import { isExecutionId } from "../coordinator/execution-id.mjs";
// Trusted local dispatcher for queued, independently signed price instructions.
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { advance, deliver, host, resumeAgreement } from "../coordinator/session.mjs";

export function claimableAgreement(record) {
  return (
    record.status === "runnable" ||
    (record.status === "running" &&
      Number.isSafeInteger(record.lease_until) &&
      record.lease_until <= Date.now())
  );
}

export async function processOffer(dir, id, run = host) {
  if (!isExecutionId(id))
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
    if (claimableAgreement(record))
      return advance(dir, await resumeAgreement(dir, run, id, record.revision), run);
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
      const r = await run(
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
        await deliver(dir, v, run);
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
