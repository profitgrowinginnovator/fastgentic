import { z } from "zod";
const label = z.string().trim().min(1).max(120);
export const auditTimelineSchema = z.strictObject({
  component: z.literal("AuditTimeline@1"),
  title: label,
  empty: label,
  revisionLabel: label,
});
const history = z
  .array(
    z.strictObject({
      revision: z.number().int().min(1).max(Number.MAX_SAFE_INTEGER),
      event: label,
      note: z.string().max(2048),
    }),
  )
  .max(32)
  .refine((v) => v.every((r, i) => i === 0 || r.revision > v[i - 1]!.revision));
export function FastgenticAuditTimeline({
  spec,
  items,
}: {
  spec: unknown;
  items: unknown;
}) {
  const view = auditTimelineSchema.safeParse(spec),
    rows = history.safeParse(items);
  if (!view.success || !rows.success)
    return <p role="alert">Invalid audit history.</p>;
  const { title, empty, revisionLabel } = view.data;
  return (
    <section aria-label={title}>
      <h3>{title}</h3>
      {rows.data.length ? (
        <ol>
          {rows.data.map((r) => (
            <li key={r.revision}>
              <strong>
                {revisionLabel} {r.revision} · {r.event}
              </strong>
              {r.note && <p>{r.note}</p>}
            </li>
          ))}
        </ol>
      ) : (
        <p>{empty}</p>
      )}
    </section>
  );
}
export const statusSummarySchema = z
  .strictObject({
    component: z.literal("StatusSummary@1"),
    title: label,
    states: z
      .array(
        z.strictObject({ id: z.string().regex(/^[a-z0-9_]{1,64}$/), label }),
      )
      .min(1)
      .max(32),
  })
  .refine((s) => new Set(s.states.map((x) => x.id)).size === s.states.length);
export function FastgenticStatusSummary({
  spec,
  value,
}: {
  spec: unknown;
  value: unknown;
}) {
  const view = statusSummarySchema.safeParse(spec);
  const state = view.success
    ? view.data.states.find((s) => s.id === value)
    : undefined;
  if (!view.success || !state) return <p role="alert">Unknown status.</p>;
  return (
    <p role="status" aria-label={view.data.title}>
      {state.label}
    </p>
  );
}
