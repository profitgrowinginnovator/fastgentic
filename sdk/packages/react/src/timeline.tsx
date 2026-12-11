import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { z } from "zod";
const id = z.string().regex(/^[a-z][a-z0-9_]{0,63}$/);
const label = z.string().trim().min(1).max(120);
const item = z.strictObject({ id, label });
const stages = {
  title: label,
  field: id,
  milestones: z.array(item).min(1).max(24),
  exceptions: z.array(item).max(8),
};
function uniqueStages(s: {
  milestones: { id: string }[];
  exceptions: { id: string }[];
}) {
  return (
    new Set([...s.milestones, ...s.exceptions].map((i) => i.id)).size ===
    s.milestones.length + s.exceptions.length
  );
}
export const processTimelineSchema = z
  .strictObject({ component: z.literal("ProcessTimeline@1"), ...stages })
  .refine(uniqueStages);
export const milestoneSummarySchema = z
  .strictObject({ component: z.literal("MilestoneSummary@1"), ...stages })
  .refine(uniqueStages);

export function FastgenticMilestoneSummary({
  spec,
  record,
}: {
  spec: unknown;
  record: unknown;
}) {
  const parsed = milestoneSummarySchema.safeParse(spec);
  if (
    !parsed.success ||
    !record ||
    typeof record !== "object" ||
    !Object.hasOwn(record, parsed.data.field)
  )
    return <p role="alert">Milestone summary unavailable.</p>;
  const { title, field, milestones, exceptions } = parsed.data;
  const current = (record as Record<string, unknown>)[field];
  const index = milestones.findIndex((i) => i.id === current);
  if (index < 0) {
    const exception = exceptions.find((i) => i.id === current);
    return exception ? (
      <p role="status">{exception.label}</p>
    ) : (
      <p role="alert">Unknown milestone.</p>
    );
  }
  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      <p>
        {index + 1} of {milestones.length} stages reached
      </p>
      <p>
        {index + 1 < milestones.length
          ? "Next stage · " + milestones[index + 1].label
          : "Final stage · " + milestones[index].label}
      </p>
    </section>
  );
}
const timelineRegistry = {
  ProcessTimeline: ({
    element,
  }: ComponentRenderProps<{
    title: string;
    labels: string[];
    current: number;
  }>) => (
    <section aria-label={element.props.title}>
      <h2>{element.props.title}</h2>
      <ol className="process-timeline">
        {element.props.labels.map((label, index) => (
          <li
            key={index}
            aria-current={index === element.props.current ? "step" : undefined}
          >
            <span>{label}</span>
            <small>
              {index < element.props.current
                ? "Reached"
                : index === element.props.current
                  ? "Current"
                  : "Upcoming"}
            </small>
          </li>
        ))}
      </ol>
    </section>
  ),
};
export function FastgenticProcessTimeline({
  spec,
  record,
}: {
  spec: unknown;
  record: unknown;
}) {
  const result = processTimelineSchema.safeParse(spec);
  if (
    !result.success ||
    !record ||
    typeof record !== "object" ||
    Array.isArray(record) ||
    !Object.hasOwn(record, result.data.field)
  )
    return <p role="alert">Unsupported process timeline.</p>;
  const s = result.data,
    current = (record as Record<string, unknown>)[s.field],
    index = s.milestones.findIndex((i) => i.id === current);
  if (index === -1) {
    const exception = s.exceptions.find((i) => i.id === current);
    return exception ? (
      <p role="status">{exception.label}</p>
    ) : (
      <p role="alert">Unknown process stage.</p>
    );
  }
  return (
    <JSONUIProvider registry={timelineRegistry}>
      <Renderer
        registry={timelineRegistry}
        spec={{
          root: "timeline",
          elements: {
            timeline: {
              type: "ProcessTimeline",
              props: {
                title: s.title,
                labels: s.milestones.map((i) => i.label),
                current: index,
              },
              children: [],
            },
          },
        }}
      />
    </JSONUIProvider>
  );
}
