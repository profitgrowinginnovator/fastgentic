import { dynamicFormSchema } from "./form.js";
import { utf8ByteLength } from "@fastgentic/client";
import { applySpecPatch, validateSpec, type Spec } from "@json-render/core";
import { z } from "zod";

const safeKey = z
  .string()
  .regex(/^[A-Za-z0-9_-]{1,64}$/)
  .refine(
    (value) => ![
      "__proto__", "prototype", "constructor", "path", "file", "file_path",
      "filesystem_path", "html", "script", "javascript", "css",
    ].includes(value),
  );
const boundedText = (max: number) => z.string().refine((value) => [...value].length <= max);
const label = boundedText(120).refine((value) => value.length > 0);
const row = z.strictObject({
  label,
  value: boundedText(2000),
});
const children = z.array(safeKey).max(64).optional();
const parameter = z.union([
  boundedText(2000),
  z.number(),
  z.boolean(),
  z.null(),
  z.strictObject({ $state: boundedText(256).refine((path) => path.startsWith("/")) }),
]);
const handler = z.strictObject({
  action: safeKey,
  params: z.record(safeKey, parameter).refine((value) => Object.keys(value).length <= 16).optional(),
});
const on = z.record(safeKey, z.union([handler, z.array(handler).min(1).max(16)]))
  .refine((value) => Object.keys(value).length <= 16)
  .optional();
const actionButton = z.strictObject({
  actionId: safeKey,
  confirmation: label.optional(),
  emphasis: z.enum(["primary", "secondary"]).optional(),
  disclosure: label.optional(),
});
export type ActionButtonProps = z.infer<typeof actionButton>;

export const presentationActionSchema = z.array(z.strictObject({
  id: z.string().regex(/^[A-Za-z0-9_-]{1,64}$/),
  label: z.string().min(1).max(120),
  reference: z.string().regex(/^[0-9a-f]{64}$/),
  form: dynamicFormSchema.optional(),
  sandbox_document: z.string().min(1).max(4096).optional(),
  text_input: z.strictObject({
    name: z.string().regex(/^[A-Za-z0-9_-]{1,64}$/),
    label: z.string().min(1).max(120),
    max_length: z.number().int().min(1).max(512),
  }).optional(),
}).refine(a=>!a.form || (a.form.action===a.id && a.form.submitLabel===a.label && !a.text_input && !a.sandbox_document))).max(32);
export type OfferedAction = z.infer<typeof presentationActionSchema>[number];

const gap = z.enum(["compact", "regular", "spacious"]).optional();
const table = z.strictObject({
  title: label,
  headers: z.array(label).min(1).max(16),
  rows: z.array(z.strictObject({
    id: boundedText(160).refine((value) => value.length > 0),
    cells: z.array(boundedText(2000)).min(1).max(16),
  })).max(100),
}).refine(({ headers, rows }) =>
  new Set(rows.map(({ id }) => id)).size === rows.length &&
  rows.every(({ cells }) => cells.length === headers.length),
);

const chart = z.strictObject({
  title: label,
  unit: boundedText(24).optional(),
  series: z.array(z.strictObject({
    label,
    value: z.number().min(0).max(1_000_000_000),
  })).min(1).max(32),
});
const metric = z.strictObject({ label, value: label, detail: boundedText(300).optional() });
const feedback = z.strictObject({
  kind: z.enum(["loading", "empty", "error", "permission-denied", "reconnecting"]),
  title: label,
  detail: boundedText(300).optional(),
});

export type ChartProps = z.infer<typeof chart>;
export type MetricProps = z.infer<typeof metric>;
export type FeedbackProps = z.infer<typeof feedback>;

export const pagedTable = z.strictObject({
  source: safeKey,
  title: label,
  key: z.string().regex(/^[a-z][a-z0-9_]{0,63}$/),
  columns: z.array(z.strictObject({
    field: z.string().regex(/^[a-z][a-z0-9_]{0,63}$/),
    label,
    format: z.enum(["text", "integer", "gbp-pence"]),
  })).min(1).max(16),
}).refine(({ columns }) => new Set(columns.map(({ field }) => field)).size === columns.length);

export type PagedTableProps = z.infer<typeof pagedTable>;

export const sourcedPresentationKinds = [
  "DocumentViewer", "DocumentComparison", "DocumentVersionHistory", "ProcessTimeline", "RiskAssessment",
  "ExecutionGraph", "TraceTimeline", "ArtifactInspector", "ProtocolInspector", "MetricsSummary",
] as const;
export type SourcedPresentationKind = (typeof sourcedPresentationKinds)[number];

const sourcedKinds: ReadonlySet<string> = new Set(sourcedPresentationKinds);
const leafKinds: ReadonlySet<string> = new Set([
  ...sourcedPresentationKinds, "Heading", "StatusBadge", "RecordTable", "PagedTable",
  "ConversationTable", "BarChart", "KPI", "PresentationState", "ActionButton",
]);

const sourceProps = z.strictObject({ title: label, source: safeKey });

const themeSchema = z.strictObject({
  mode: z.enum(["light", "dark", "system"]).optional(),
  accent: z.enum(["indigo", "teal"]).optional(),
});
function node<const Name extends string, Props extends z.ZodType>(
  type: Name,
  props: Props,
) {
  return z.strictObject({ type: z.literal(type), props, children, on });
}

const specSchema = z.strictObject({
  root: safeKey,
  catalogue: z.literal("fastgentic.presentation@1").optional(),
  theme: themeSchema.optional(),
  elements: z.record(
    safeKey,
    z.discriminatedUnion("type", [
      node("Answer", z.strictObject({ text: boundedText(2000) })),
      node("RecordDetail", z.strictObject({ title: label, rows: z.array(row).max(32) })),
      node("RecordTable", table),
      node("PagedTable", pagedTable),
      node("ConversationTable", z.strictObject({ title: label })),
      node("BarChart", chart),
      node("KPI", metric),
      node("Accordion", z.strictObject({ title: label })),
      node("ActionButton", actionButton),
      node("PresentationState", feedback),
      node("Stack", z.strictObject({ gap })),
      node("Grid", z.strictObject({
        gap,
        columns: z.union([z.literal(1), z.literal(2), z.literal(3)]).optional(),
      })),
      node("Card", z.strictObject({
        title: label.optional(),
        description: boundedText(300).optional(),
      })),
      node("Heading", z.strictObject({
        text: label,
        level: z.union([z.literal(2), z.literal(3), z.literal(4)]).optional(),
      })),
      node("StatusBadge", z.strictObject({
        label,
        tone: z.enum(["neutral", "success", "warning", "danger"]).optional(),
      })),
      ...sourcedPresentationKinds.map(kind => node(kind, sourceProps)),
    ]),
  ),
});
const patchSchema = z
  .array(
    z.strictObject({
      op: z.literal("replace"),
      path: z.string().max(128),
      value: boundedText(2000),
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
    utf8ByteLength(JSON.stringify(parsed.data)) > 65536
  )
    return null;
  const visited = new Set<string>();
  const placedActions = new Set<string>();
  function visit(key: string, depth: number): boolean {
    if (depth > 16 || visited.has(key) || !Object.hasOwn(elements, key))
      return false;
    visited.add(key);
    const element = elements[key];
    const descendants = element.children ?? [];
    if ((descendants.length && leafKinds.has(element.type)) ||
        (element.on && sourcedKinds.has(element.type)))
      return false;
    if (element.type === "ActionButton") {
      const press = element.on?.press;
      if (!press || Array.isArray(press) || press.params !== undefined ||
          Object.keys(element.on ?? {}).length !== 1 ||
          press.action !== element.props.actionId || placedActions.has(press.action))
        return false;
      placedActions.add(press.action);
    }
    return descendants.every((child) =>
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
    const match = /^\/elements\/([A-Za-z0-9_-]{1,64})\/props\/(.+)$/.exec(patch.path);
    if (!match || !Object.hasOwn(elements, match[1])) return null;
    const target = elements[match[1]];
    const path = match[2];
    const row = /^rows\/(0|[1-9][0-9]?)\/value$/.exec(path);
    const cell = /^rows\/(0|[1-9][0-9]?)\/cells\/(0|[1-9][0-9]?)$/.exec(path);
    const text = path === "text" && (target.type === "Answer" || target.type === "Heading");
    const detail = row && target.type === "RecordDetail" && Number(row[1]) < target.props.rows.length;
    const table = cell && target.type === "RecordTable" &&
      Number(cell[2]) < (target.props.rows[Number(cell[1])]?.cells.length ?? 0);
    if (!text && !detail && !table) return null;
    current = applySpecPatch(current, patch);
  }
  return utf8ByteLength(JSON.stringify(current)) <= 65536 &&
    specSchema.safeParse(current).success &&
    validateSpec(current, { checkOrphans: true }).valid
    ? current
    : null;
}

export function signedPresentationTheme(value: unknown) {
  if (!value || typeof value !== "object" || !("theme" in value)) return undefined;
  const theme = themeSchema.safeParse(value.theme);
  return theme.success ? theme.data : undefined;
}
