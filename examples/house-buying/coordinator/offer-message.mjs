export function offerMessage(v) {
  return JSON.stringify([
    "fastgentic.offer-consent.v1",
    v.role,
    v.tenant,
    v.case_id,
    v.offer_revision,
    v.price_pence,
    v.execution,
    v.revision,
    v.subscription,
    v.event_id,
    v.choice,
    v.expires,
  ]);
}
