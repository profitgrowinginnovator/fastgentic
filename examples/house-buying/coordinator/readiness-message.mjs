// Shared by the human signing screen and the two independently deployed firms.
export const readinessSchema = "fastgentic.exchange-readiness@1";
export function recipient(role) {
  if (role !== "buyer" && role !== "seller") throw Error("Unknown firm");
  return role === "buyer" ? "willow-seller-firm" : "willow-buyer-firm";
}
export function readinessMessage(authority, proposal, commitment) {
  return JSON.stringify({
    schema: readinessSchema,
    recipient: recipient(authority.role),
    resource: authority.case_id,
    message_id: authority.event,
    expires_ms: authority.expiry,
    payload: {
      notice: JSON.stringify([
        authority.revision,
        proposal,
        authority.due_day,
        commitment,
        authority.expiry,
      ]),
    },
  });
}
export function acknowledgement(document) {
  return JSON.stringify([
    "fastgentic.readiness-acknowledgement@1",
    "coordinator",
    document,
  ]);
}
