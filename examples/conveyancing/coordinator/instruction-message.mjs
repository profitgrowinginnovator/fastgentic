export const clientActors = Object.freeze({ buyer: "sarah", seller: "james" });
export function instructionMessage(v) {
  return JSON.stringify([
    "fastgentic.case-instruction@1",
    "coordinator",
    v.case_id,
    v.role,
    v.actor,
    v.decision,
    v.earliest,
    v.latest,
    v.expiry,
  ]);
}
