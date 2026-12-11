import { z } from "zod";
import { FastgenticRecordDetail, recordDetailSchema } from "./records.js";

const heading = z.string().trim().min(1).max(100);
export const offerComparisonSchema = z
  .strictObject({
    component: z.literal("OfferComparison@1"),
    title: heading,
    acceptedLabel: heading,
    proposedLabel: heading,
    fields: recordDetailSchema.shape.fields,
  })
  .refine(
    (s) => new Set(s.fields.map((f) => f.field)).size === s.fields.length,
  );

type Version = { revision: number; values: Record<string, unknown> };
export function FastgenticOfferComparison({
  spec,
  accepted,
  proposed,
}: {
  spec: unknown;
  accepted: Version;
  proposed: Version;
}) {
  const result = offerComparisonSchema.safeParse(spec);
  if (
    !result.success ||
    !Number.isSafeInteger(accepted?.revision) ||
    accepted.revision < 1 ||
    !Number.isSafeInteger(proposed?.revision) ||
    proposed.revision <= accepted.revision
  )
    return <p role="alert">Comparable revisions unavailable.</p>;
  const { title, acceptedLabel, proposedLabel, fields } = result.data;
  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      {[
        { label: acceptedLabel, version: accepted },
        { label: proposedLabel, version: proposed },
      ].map(({ label, version }) => {
        return (
          <FastgenticRecordDetail
            key={version.revision}
            spec={{
              component: "RecordDetail@1",
              title: label + " · revision " + version.revision,
              fields,
            }}
            record={version.values}
          />
        );
      })}
    </section>
  );
}
