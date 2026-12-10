// Read only the two known filenames from the local visitor's handoff directory.
import { openSync, closeSync, readSync, fstatSync, constants } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { onboard } from "../coordinator/instruction.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";

export async function relayInstruction(root, role) {
  if (role !== "buyer" && role !== "seller")
    throw Error("Unknown instruction recipient");
  let file;
  try {
    file = openSync(
      join(root, "instructions", role + "-instruction.json"),
      constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK,
    );
  } catch (e) {
    if (e.code === "ENOENT") return;
    throw e;
  }
  let envelope;
  try {
    const stat = fstatSync(file);
    if (!stat.isFile() || stat.size < 2 || stat.size > 2048)
      throw Error("Invalid instruction file");
    const buffer = Buffer.alloc(2049);
    const length = readSync(file, buffer, 0, buffer.length, 0);
    if (length !== stat.size) throw Error("Incomplete instruction");
    envelope = JSON.parse(buffer.subarray(0, length).toString("utf8"));
  } finally {
    closeSync(file);
  }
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
