import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { preparePropertyServices } from "./property-workspace.mjs";
import { invokeScoped } from "../scoped-invocation.mjs";
import { services } from "../services.mjs";
const work = mkdtempSync(join(tmpdir(), "fastgentic-signed-property-"));
const processes = services(),
  case_id = "FG-CONV-001",
  document = "a".repeat(64);
try {
  await preparePropertyServices(work);
  for (const service of [
    "search",
    "identity",
    "bank",
    "calendar",
    "registry",
  ]) {
    const child = await processes.launch(
      process.execPath,
      [
        fileURLToPath(new URL("property-services.mjs", import.meta.url)),
        join(work, service, "service.json"),
      ],
      { stdio: ["ignore", "pipe", "inherit"] },
    );
    await Promise.race([
      once(child.stdout, "data", { signal: AbortSignal.timeout(10000) }),
      once(child, "exit").then(() => {
        throw Error(service + " service exited");
      }),
    ]);
  }
  const invoke = (actor, name, args) =>
    invokeScoped(work, "propertyservices", actor, name, { case_id, ...args });
  const search = await invoke("search", "order_search", {
    idempotency_key: "search-1",
    search: "planning",
  });
  assert.equal(
    (await invoke("search", "get_search_report", { receipt: search.receipt }))
      .report,
    search.report,
  );
  const gift = await invoke("identity", "request_check", {
    idempotency_key: "gift-1",
    evidence_digest: document,
  });
  assert.equal(gift.status, "human_review_required");
  assert.equal(
    (await invoke("bank", "get_mortgage_status", { revision: 2 }))
      .approved_pence,
    50000000,
  );
  assert.equal(
    (
      await invoke("bank", "verify_payment_details", {
        reference: "unverified-change",
      })
    ).matches,
    false,
  );
  const args = { idempotency_key: "slot-1", day: 32 };
  const slot = await invoke("calendar", "reserve_completion_slot", args);
  assert.deepEqual(
    await invoke("calendar", "reserve_completion_slot", args),
    slot,
  );
  assert.equal(
    (
      await invoke("calendar", "cancel_reservation", {
        reservation: slot.receipt,
        idempotency_key: "cancel-1",
      })
    ).status,
    "cancelled",
  );
  assert.equal(
    (
      await invoke("registry", "request_signature", {
        document,
        idempotency_key: "sig-1",
      })
    ).status,
    "awaiting_signature",
  );
  await assert.rejects(invoke("bank", "reserve_completion_slot", args));
  const db = new DatabaseSync(join(work, "state/executions.sqlite"), {
    readOnly: true,
  });
  try {
    const rows = db
      .prepare(
        "SELECT target,state,json_type(receipt,'$.completed') AS completed,count(*) count FROM effects GROUP BY target,state,completed ORDER BY target,state",
      )
      .all();
    assert.deepEqual(
      new Set(rows.map((r) => r.target)),
      new Set([
        "search_service",
        "identity_service",
        "bank_service",
        "calendar_service",
        "registry_service",
      ]),
    );
    assert.ok(
      rows.every((r) => r.state === "receipt" && r.completed === "array"),
    );
    console.log("Signed application effects", JSON.stringify(rows));
  } finally {
    db.close();
  }
} finally {
  try {
    await processes.close();
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
