// Local delivery worker. The signed case decision precedes revoking pending consent.
import { isExecutionId } from "./execution-id.mjs";
import { readdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { join } from "node:path";
import { read } from "../../travel/runtime.mjs";
import { host } from "./session.mjs";
export async function withdrawCase(dir, input) {
  const result = await host(
    dir,
    "run",
    "coordinator",
    "withdraw",
    "coordinator.withdraw@1",
    input,
  );
  if (result.status !== "completed")
    throw Error("Withdrawal failed: " + result.failure);
  const cancelled = [];
  for (const file of readdirSync(dir)) {
    if (!file.startsWith("offer-") || !file.endsWith(".json")) continue;
    const id = file.slice(6, -5);
    if (!isExecutionId(id) || read(join(dir, file)).case_id !== input.case_id) continue;
    // Inspect the operator-owned local runtime, without resuming or claiming work.
    const db = new DatabaseSync(join(dir, "state/executions.sqlite"), {
      readOnly: true,
    });
    let state;
    try {
      state = db
        .prepare(
          "SELECT lower(status) AS status, revision, json_extract(record,'$.subscription') AS subscription FROM executions WHERE tenant=? AND id=? AND json_extract(record,'$.actor')=? AND json_extract(record,'$.route')=?",
        )
        .get("local", id, "coordinator", "agree");
    } finally {
      db.close();
    }
    if (!state) throw Error("Consent correlation missing: " + id);
    if (state.status === "cancelled") {
      cancelled.push(id);
      continue;
    }
    if (["completed", "failed"].includes(state.status)) continue;
    if (state.subscription === "effects")
      throw Error("Consent requires effect reconciliation: " + id);
    const stop = await host(
      dir,
      "cancel",
      "engine",
      id,
      String(state.revision),
    );
    if (stop.status !== "cancelled")
      throw Error("Consent cancellation must be retried: " + id);
    cancelled.push(id);
  }
  return { withdrawal: JSON.parse(result.output_json), cancelled };
}
