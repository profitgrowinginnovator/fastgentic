/** Redacted persisted journal data. A receipt is not proof of business success. */
export interface InspectedEffect {
  id: string;
  target: string;
  state: string;
}
export interface EffectInspection {
  execution: string;
  revision: number;
  effects: InspectedEffect[];
}
const object = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const label = (v: unknown): v is string =>
  typeof v === "string" && v.length > 0 && v.length <= 1024;

/** Supply an authenticated, read-only history transport. Reauthorise each request.
 * No partial snapshot is returned on cancellation, revision change or budget exhaustion.
 * Transport implementations must honour the supplied AbortSignal.
 */
export async function inspectEffects(
  read: (
    query: { op: "inspect_effects"; execution: string; after?: string },
    signal: AbortSignal,
  ) => Promise<unknown>,
  execution: string,
  signal: AbortSignal,
  maxPages = 16,
): Promise<EffectInspection> {
  if (
    !label(execution) ||
    !Number.isSafeInteger(maxPages) ||
    maxPages < 1 ||
    maxPages > 64
  )
    throw new Error("Invalid inspection budget or execution");
  let revision: number | undefined;
  let after: string | undefined;
  const effects: InspectedEffect[] = [];
  for (let i = 0; i < maxPages; i++) {
    signal.throwIfAborted();
    const page = await read(
      {
        op: "inspect_effects",
        execution,
        ...(after === undefined ? {} : { after }),
      },
      signal,
    );
    signal.throwIfAborted();
    if (
      !object(page) ||
      !Number.isSafeInteger(page.revision) ||
      (page.revision as number) < 0 ||
      typeof page.more !== "boolean" ||
      !Array.isArray(page.effects) ||
      page.effects.length > 32
    )
      throw new Error("Invalid effect inspection page");
    if (revision !== undefined && revision !== page.revision)
      throw new Error("Execution changed; refresh inspection");
    revision = page.revision as number;
    for (const item of page.effects) {
      if (
        !object(item) ||
        !label(item.id) ||
        !label(item.target) ||
        !label(item.state) ||
        (after !== undefined && item.id <= after)
      )
        throw new Error("Invalid effect inspection order or row");
      // Deliberately discard privileged fields, input digests and receipts.
      effects.push({ id: item.id, target: item.target, state: item.state });
      after = item.id;
    }
    if (!page.more) return { execution, revision, effects };
    if (page.effects.length === 0) throw new Error("Empty continuation page");
  }
  throw new Error("Effect inspection exceeded page budget");
}
