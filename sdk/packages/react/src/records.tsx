import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { z } from "zod";

const property = z.string().regex(/^[a-z][a-z0-9_]{0,63}$/);
const column = z.strictObject({
  field: property,
  label: z.string().trim().min(1).max(100),
  format: z.enum(["text", "integer", "gbp-pence"]),
});

export const recordDetailSchema = z
  .strictObject({
    component: z.literal("RecordDetail@1"),
    title: z.string().trim().min(1).max(120),
    fields: z.array(column).min(1).max(32),
  })
  .refine(
    (spec) =>
      new Set(spec.fields.map((f) => f.field)).size === spec.fields.length,
  );

type Row = { label: string; value: string };
export const recordDetailRegistry = {
  RecordDetail: ({
    element,
    children,
  }: ComponentRenderProps<{ title: string; rows: Row[] }>) => (
    <section className="fg-record-detail" aria-label={element.props.title}>
      <h2>{element.props.title}</h2>
      <dl>
        {element.props.rows.map((row, i) => (
          <div key={i}>
            <dt>{row.label}</dt>
            <dd>{row.value}</dd>
          </div>
        ))}
      </dl>
      {children}
    </section>
  ),
};

export function FastgenticRecordDetail({
  spec,
  record,
}: {
  spec: unknown;
  record: unknown;
}) {
  const result = recordDetailSchema.safeParse(spec);
  if (
    !result.success ||
    !record ||
    typeof record !== "object" ||
    Array.isArray(record)
  )
    return <p role="alert">Unsupported record presentation.</p>;
  const rows: Row[] = [];
  for (const f of result.data.fields) {
    if (!Object.hasOwn(record, f.field))
      return <p role="alert">Record field unavailable.</p>;
    const raw = (record as Record<string, unknown>)[f.field];
    if (
      f.format === "text"
        ? typeof raw !== "string" || raw.length > 2000
        : typeof raw !== "number" || !Number.isSafeInteger(raw)
    )
      return <p role="alert">Invalid record field.</p>;
    const value =
      f.format === "gbp-pence"
        ? new Intl.NumberFormat("en-GB", {
            currency: "GBP",
            style: "currency",
          }).format(Number(raw) / 100)
        : String(raw);
    rows.push({ label: f.label, value });
  }
  return (
    <JSONUIProvider registry={recordDetailRegistry}>
      <Renderer
        registry={recordDetailRegistry}
        spec={{
          root: "detail",
          elements: {
            detail: {
              type: "RecordDetail",
              props: { title: result.data.title, rows },
              children: [],
            },
          },
        }}
      />
    </JSONUIProvider>
  );
}
