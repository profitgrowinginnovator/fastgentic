import { useState } from "react";
import { applySpecPatch, validateSpec, type Spec } from "@json-render/core";
import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { z } from "zod";
import { recordDetailRegistry } from "./records.js";

const safeKey = z
  .string()
  .regex(/^[A-Za-z0-9_-]{1,64}$/)
  .refine(
    (value) => !["__proto__", "constructor", "prototype"].includes(value),
  );
const row = z.strictObject({
  label: z.string().min(1).max(120),
  value: z.string().max(2000),
});
const children = z.array(safeKey).max(64).optional();
const handler = z.strictObject({ action: safeKey, params: z.record(z.string(), z.unknown()).optional() });
const on = z.record(safeKey, z.union([handler, z.array(handler).min(1).max(16)])).optional();
const actionSchema = z.array(z.strictObject({
  id: safeKey,
  label: z.string().min(1).max(120),
  reference: z.string().regex(/^[0-9a-f]{64}$/),
})).max(32);
const specSchema = z.strictObject({
  root: safeKey,
  elements: z.record(
    safeKey,
    z.discriminatedUnion("type", [
      z.strictObject({
        type: z.literal("Answer"),
        props: z.strictObject({ text: z.string().max(2000) }),
        children,
        on,
      }),
      z.strictObject({
        type: z.literal("RecordDetail"),
        props: z.strictObject({
          title: z.string().min(1).max(120),
          rows: z.array(row).max(32),
        }),
        children,
        on,
      }),
    ]),
  ),
});
const patchSchema = z
  .array(
    z.strictObject({
      op: z.literal("replace"),
      path: z.string().max(128),
      value: z.string().max(2000),
    }),
  )
  .max(32);

export function updateSignedPresentation(
  spec: unknown,
  patches: unknown = [],
): Spec | null {
  const parsed = specSchema.safeParse(spec);
  const updates = patchSchema.safeParse(patches);
  if (!parsed.success || !updates.success) return null;
  const { root, elements } = parsed.data;
  if (
    Object.keys(elements).length > 128 ||
    new TextEncoder().encode(JSON.stringify(parsed.data)).length > 65536
  )
    return null;
  const visited = new Set<string>();
  function visit(key: string, depth: number): boolean {
    if (depth > 16 || visited.has(key) || !Object.hasOwn(elements, key))
      return false;
    visited.add(key);
    return (elements[key].children ?? []).every((child) =>
      visit(child, depth + 1),
    );
  }
  if (!visit(root, 1) || visited.size !== Object.keys(elements).length)
    return null;

  // Action dispatch goes through the gateway's issued references.
  const renderElements = Object.fromEntries(
    Object.entries(elements).map(([key, { on: _handlers, ...element }]) => [key, element]),
  );
  let current: Spec = { root, elements: renderElements };
  for (const patch of updates.data) {
    const match =
      /^\/elements\/([A-Za-z0-9_-]{1,64})\/props\/(text|rows\/(0|[1-9][0-9]?)\/value)$/.exec(
        patch.path,
      );
    if (!match || !Object.hasOwn(elements, match[1])) return null;
    const target = elements[match[1]];
    if (
      match[2] === "text"
        ? target.type !== "Answer"
        : target.type !== "RecordDetail" ||
          Number(match[3]) >= target.props.rows.length
    )
      return null;
    current = applySpecPatch(current, patch);
  }
  return new TextEncoder().encode(JSON.stringify(current)).length <= 65536 &&
    validateSpec(current, { checkOrphans: true }).valid
    ? current
    : null;
}

export const answerRegistry = {
  Answer: ({ element, children }: ComponentRenderProps<{ text: string }>) => (
    <>
      <output aria-live="polite">{element.props.text}</output>
      {children}
    </>
  ),
};

const registry = { ...answerRegistry, ...recordDetailRegistry };

export function FastgenticSignedPresentation({
  spec,
  patches,
  actions,
  onAction,
}: {
  spec: unknown;
  patches?: unknown;
  actions?: unknown;
  onAction?: (reference: string) => Promise<void>;
}) {
  const [pending, setPending] = useState(false);
  const [used, setUsed] = useState<string>();
  const [failed, setFailed] = useState(false);
  const offered = actionSchema.safeParse(actions ?? []);
  const view = updateSignedPresentation(spec, patches);
  if (!view) return <p role="alert">Unsupported presentation.</p>;
  return (
    <JSONUIProvider registry={registry}>
      <Renderer spec={view} registry={registry} />
      {onAction && offered.success && offered.data.map(({ id, label, reference }) => (
        <button key={id} type="button" disabled={pending || used === reference}
          onClick={async () => {
            setPending(true);
            setFailed(false);
            setUsed(reference);
            try {
              await onAction(reference);
            } catch {
              setFailed(true);
            } finally {
              setPending(false);
            }
          }}>{label}</button>
      ))}
      {failed && <p role="alert">Action could not be confirmed. Refresh the execution before trying again.</p>}
    </JSONUIProvider>
  );
}
