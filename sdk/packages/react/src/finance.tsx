import { z } from "zod";

const label = z.string().trim().min(1).max(120);
export const financialBreakdownSchema = z
  .strictObject({
    component: z.literal("FinancialBreakdown@1"),
    title: label,
    currency: z.enum(["GBP", "EUR", "USD", "JPY"]),
    lines: z
      .array(
        z.strictObject({
          field: z.string().regex(/^[a-z][a-z0-9_]{0,63}$/),
          label,
        }),
      )
      .min(1)
      .max(32),
  })
  .refine(
    (s) => new Set(s.lines.map((line) => line.field)).size === s.lines.length,
  );

export function FastgenticFinancialBreakdown({
  spec,
  record,
}: {
  spec: unknown;
  record: unknown;
}) {
  const parsed = financialBreakdownSchema.safeParse(spec);
  if (
    !parsed.success ||
    !record ||
    typeof record !== "object" ||
    Array.isArray(record)
  )
    return <p role="alert">Invalid financial breakdown.</p>;
  const { currency, lines, title } = parsed.data;
  const format = new Intl.NumberFormat("en-GB", {
    style: "currency",
    currency,
  });
  const digits = format.resolvedOptions().maximumFractionDigits ?? 0;
  const rows = [];
  for (const { field, label } of lines) {
    const amount = (record as Record<string, unknown>)[field];
    if (
      !Object.hasOwn(record, field) ||
      typeof amount !== "number" ||
      !Number.isSafeInteger(amount)
    )
      return <p role="alert">Financial amount unavailable.</p>;
    // Split whole and fractional units before formatting to preserve integer precision.
    const minor = BigInt(amount);
    const scale = 10n ** BigInt(digits);
    const whole = minor / scale;
    const fraction = (BigInt(Math.abs(amount)) % scale)
      .toString()
      .padStart(digits, "0");
    const formatted = format
      .formatToParts(amount < 0 && whole === 0n ? -0 : whole)
      .map((part) => (part.type === "fraction" ? fraction : part.value))
      .join("");
    rows.push(
      <div key={field}>
        <dt>{label}</dt>
        <dd>{formatted}</dd>
      </div>,
    );
  }
  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      <dl>{rows}</dl>
    </section>
  );
}
