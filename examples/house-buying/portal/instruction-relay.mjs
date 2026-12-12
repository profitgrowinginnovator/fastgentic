// Read only the two known filenames from the local visitor's handoff directory.
import { readHandoff } from "./handoff-file.mjs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { onboard } from "../coordinator/instruction.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";

export async function relayInstruction(root, role) {
  if (role !== "buyer" && role !== "seller")
    throw Error("Unknown instruction recipient");
  const envelope = readHandoff(
    join(root, "instructions", role + "-instruction.json"),
  );
  if (envelope === undefined) return;
  if (envelope.role !== role || envelope.case_id !== "FG-CONV-001")
    throw Error("Mismatched recipient");
  const dir = join(root, "sale/coordinator");
  const state = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    // The signed application accepts at most one instruction per role and case.
    if (
      state
        .prepare("SELECT 1 FROM participant WHERE case_id=? AND role=?")
        .get(envelope.case_id, role)
    )
      return;
  } finally {
    state.close();
  }
  return onboard(dir, envelope, (identity, route, input) =>
    invokeDelivery(dir, "coordinator", identity, route, input),
  );
}
