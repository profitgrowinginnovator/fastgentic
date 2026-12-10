import { useState } from "react";
import { z } from "zod";
const label = z.string().trim().min(1).max(120);
const id = z.string().regex(/^[a-z][a-z0-9_]{0,63}$/);
const base = { id, label };
const field = z.discriminatedUnion("type", [
  z.strictObject({
    ...base,
    type: z.literal("text"),
    maxLength: z.number().int().min(1).max(4096),
  }),
  z.strictObject({
    ...base,
    type: z.literal("choice"),
    options: z
      .array(z.strictObject({ value: id, label }))
      .min(1)
      .max(20),
  }),
]);
export const dynamicFormSchema = z
  .strictObject({
    component: z.literal("DynamicForm@1"),
    title: label,
    action: id,
    submitLabel: label,
    fields: z.array(field).min(1).max(16),
  })
  .refine(
    (s) =>
      new Set(s.fields.map((f) => f.id)).size === s.fields.length &&
      s.fields.every(
        (f) =>
          f.type === "text" ||
          new Set(f.options.map((o) => o.value)).size === f.options.length,
      ),
  );
type Values = Record<string, string>;
export function FastgenticDynamicForm({
  spec,
  initial,
  commands,
  busy = false,
}: {
  spec: unknown;
  initial: Values;
  commands: Readonly<Record<string, (values: Values) => void>>;
  busy?: boolean;
}) {
  const result = dynamicFormSchema.safeParse(spec);
  const [values, setValues] = useState<Values>(() => ({ ...initial }));
  if (
    !result.success ||
    !Object.hasOwn(commands, result.data.action) ||
    typeof commands[result.data.action] !== "function"
  )
    return <p role="alert">Unsupported form.</p>;
  const { fields, title, submitLabel, action } = result.data;
  const valid = fields.every((f) => {
    const v = Object.hasOwn(values, f.id) ? values[f.id] : "";
    return (
      typeof v === "string" &&
      (f.type === "choice"
        ? f.options.some((o) => o.value === v)
        : !!v.trim() && v.length <= f.maxLength)
    );
  });
  return (
    <form
      aria-label={title}
      onSubmit={(e) => {
        e.preventDefault();
        if (valid && !busy)
          commands[action](
            Object.fromEntries(fields.map((f) => [f.id, values[f.id]])),
          );
      }}
    >
      <fieldset disabled={busy}>
        <legend>{title}</legend>
        {fields.map((f) => {
          const value = Object.hasOwn(values, f.id) ? values[f.id] : "";
          const update = (v: string) =>
            setValues((prev) => ({ ...prev, [f.id]: v }));
          return (
            <label key={f.id}>
              {f.label}
              {f.type === "choice" ? (
                <select
                  required
                  value={value}
                  onChange={(e) => update(e.target.value)}
                >
                  <option value="">Choose an answer</option>
                  {f.options.map((o) => (
                    <option key={o.value} value={o.value}>
                      {o.label}
                    </option>
                  ))}
                </select>
              ) : (
                <textarea
                  required
                  maxLength={f.maxLength}
                  value={value}
                  onChange={(e) => update(e.target.value)}
                />
              )}
            </label>
          );
        })}
        <button disabled={!valid || busy}>{submitLabel}</button>
      </fieldset>
    </form>
  );
}
