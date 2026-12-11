import { z } from "zod";
const label = z.string().trim().min(1).max(120);
const reference = z.strictObject({
  id: z.string().regex(/^[a-z][a-z0-9-]{0,79}$/),
  version: z.number().int().min(1).max(Number.MAX_SAFE_INTEGER),
});
const references = z
  .array(reference)
  .max(16)
  .refine(
    (rows) =>
      new Set(rows.map((r) => r.id + ":" + r.version)).size === rows.length,
  );
export const evidencePanelSchema = z.strictObject({
  component: z.literal("EvidencePanel@1"),
  title: label,
  empty: label,
});
export function FastgenticEvidencePanel({
  spec,
  items,
  open,
  busy = false,
}: {
  spec: unknown;
  items: unknown;
  open: (item: z.infer<typeof reference>) => void;
  busy?: boolean;
}) {
  const view = evidencePanelSchema.safeParse(spec),
    refs = references.safeParse(items);
  if (!view.success || !refs.success)
    return <p role="alert">Unsupported evidence references.</p>;
  return (
    <section aria-label={view.data.title} aria-busy={busy}>
      <h3>{view.data.title}</h3>
      {refs.data.length === 0 ? (
        <p>{view.data.empty}</p>
      ) : (
        refs.data.map((r) => (
          <button
            type="button"
            disabled={busy}
            key={r.id + ":" + r.version}
            onClick={() => open(r)}
          >
            {r.id} · version {r.version}
          </button>
        ))
      )}
    </section>
  );
}
export const riskAssessmentSchema = z.strictObject({
  component: z.literal("RiskAssessment@1"),
  title: label,
  findingLabel: label,
  decisionLabel: label,
  documentLabel: label,
  executionLabel: label,
});
const assessment = z.strictObject({
  finding: z.string().trim().min(1).max(4096),
  decision: z.string().trim().min(1).max(1024),
  document: z.string().regex(/^[a-f0-9]{64}$/),
  execution: z.string().regex(/^[a-zA-Z0-9_-]{1,160}$/),
});
export function FastgenticRiskAssessment({
  spec,
  record,
}: {
  spec: unknown;
  record: unknown;
}) {
  const view = riskAssessmentSchema.safeParse(spec),
    row = assessment.safeParse(record);
  if (!view.success || !row.success)
    return <p role="alert">Invalid assessment evidence.</p>;
  const s = view.data,
    r = row.data;
  return (
    <section aria-label={s.title}>
      <h2>{s.title}</h2>
      <dl>
        <dt>{s.findingLabel}</dt>
        <dd>{r.finding}</dd>
        <dt>{s.decisionLabel}</dt>
        <dd>{r.decision}</dd>
        <dt>{s.documentLabel}</dt>
        <dd>{r.document}</dd>
        <dt>{s.executionLabel}</dt>
        <dd>{r.execution}</dd>
      </dl>
    </section>
  );
}
