// Only synthetic example profiles use this bounded session lifetime.
export function demoExpiry(now = Date.now()) {
  const raw = process.env.FASTGENTIC_DEMO_SESSION_MS;
  const lifetime = raw === undefined ? 3600000 : Number(raw);
  if (
    !Number.isSafeInteger(lifetime) ||
    lifetime < 60000 ||
    lifetime > 14400000
  )
    throw Error(
      "Synthetic session lifetime must be between one minute and four hours",
    );
  return now + lifetime;
}
