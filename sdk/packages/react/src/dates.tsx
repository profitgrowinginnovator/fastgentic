import { z } from "zod";
import { useState } from "react";
import { FastgenticRecordDetail } from "./records.js";

const label = z.string().trim().min(1).max(120);
const field = z.string().regex(/^[a-z][a-z0-9_]{0,63}$/);
export const dateNegotiatorSchema = z
  .strictObject({
    component: z.literal("DateNegotiator@1"),
    title: label,
    proposals: z.array(z.strictObject({ field, label })).min(2).max(8),
    agreedField: field,
    awaiting: label,
    agreed: label,
    missing: label,
    dayLabel: label,
    inputLabel: label,
    submitLabel: label,
  })
  .refine(
    (s) =>
      new Set([s.agreedField, ...s.proposals.map((p) => p.field)]).size ===
      s.proposals.length + 1,
  );

export function FastgenticDateNegotiator({
  spec,
  record,
  busy = false,
  onSuggest,
}: {
  spec: unknown;
  record: unknown;
  busy?: boolean;
  onSuggest?: (day: number) => void;
}) {
  const [day, setDay] = useState("");
  const parsed = dateNegotiatorSchema.safeParse(spec);
  if (
    !parsed.success ||
    !record ||
    typeof record !== "object" ||
    Array.isArray(record)
  )
    return <p role="alert">Unsupported date presentation.</p>;
  const s = parsed.data,
    values = record as Record<string, unknown>;
  for (const key of [s.agreedField, ...s.proposals.map((p) => p.field)]) {
    const value = values[key];
    if (
      !Object.hasOwn(values, key) ||
      typeof value !== "number" ||
      !Number.isSafeInteger(value) ||
      value < 0 ||
      value > 36500
    )
      return <p role="alert">Invalid date record.</p>;
  }
  const display = (value: unknown) =>
    value ? s.dayLabel + " " + value : s.missing;
  const agreed = values[s.agreedField];
  return (
    <>
      <FastgenticRecordDetail
        spec={{
          component: "RecordDetail@1",
          title: s.title,
          fields: s.proposals.map((p) => ({ ...p, format: "text" })),
        }}
        record={Object.fromEntries(
          s.proposals.map((p) => [p.field, display(values[p.field])]),
        )}
      />
      <p role="status">{agreed ? s.agreed + " " + agreed : s.awaiting}</p>
      {!agreed && onSuggest && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const n = Number(day);
            if (!busy && Number.isSafeInteger(n) && n >= 1 && n <= 36500)
              onSuggest(n);
          }}
        >
          <label>
            {s.inputLabel}
            <input
              type="number"
              min="1"
              max="36500"
              step="1"
              required
              value={day}
              onChange={(e) => setDay(e.target.value)}
            />
          </label>
          <button disabled={busy || !day}>{s.submitLabel}</button>
        </form>
      )}
    </>
  );
}
