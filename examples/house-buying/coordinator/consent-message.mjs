// The signing browser and the coordinator verifier use the same ordered payload.
export const legalAuthorityFormat = "fastgentic.exchange-authorisation@1";
export function consentMessage(v) {
  return JSON.stringify([
    legalAuthorityFormat,
    v.role,
    v.actor,
    v.audience,
    v.case_id,
    v.revision,
    v.due_day,
    v.dossier,
    v.event,
    v.expiry,
  ]);
}
