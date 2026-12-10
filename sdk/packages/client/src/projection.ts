// A snapshot read must check the caller's current authority. Only read-only operations are retried.
export async function* watchProjection<T extends { sequence: number }>(
  read: (signal: AbortSignal) => Promise<T>,
  after: number,
  signal: AbortSignal,
  options: { intervalMs?: number; maxReads?: number } = {},
) {
  const interval = options.intervalMs ?? 10000,
    budget = options.maxReads ?? 24;
  if (
    !Number.isSafeInteger(after) ||
    after < 0 ||
    !Number.isSafeInteger(interval) ||
    interval < 50 ||
    interval > 60000 ||
    !Number.isSafeInteger(budget) ||
    budget < 1 ||
    budget > 120
  )
    throw new Error("Invalid snapshot subscription budget");
  let cursor = after,
    failures = 0;
  for (let i = 0; i < budget && !signal.aborted; i++) {
    try {
      const row = await read(signal);
      if (signal.aborted) return;
      if (!Number.isSafeInteger(row.sequence) || row.sequence < cursor)
        throw new Error("Invalid snapshot sequence");
      failures = 0;
      if (row.sequence > cursor) {
        cursor = row.sequence;
        yield row;
      }
    } catch (error) {
      if (signal.aborted) return;
      const status = (error as { status?: number })?.status;
      if (
        ++failures > 3 ||
        !(
          error instanceof TypeError ||
          (typeof status === "number" && [429, 503, 504].includes(status))
        )
      )
        throw error;
    }
    if (i + 1 === budget || signal.aborted) return;
    await new Promise<void>((resolve) => {
      const done = () => {
        clearTimeout(timer);
        signal.removeEventListener("abort", done);
        resolve();
      };
      const timer = setTimeout(done, Math.min(60000, interval * 2 ** failures));
      signal.addEventListener("abort", done, { once: true });
      if (signal.aborted) done();
    });
  }
}
