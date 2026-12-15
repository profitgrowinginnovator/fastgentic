import { useState } from "react";
import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { z } from "zod";
import { recordDetailRegistry } from "./records.js";
import { recordTableRegistry } from "./table.js";

import { signedPresentationTheme, updateSignedPresentation, type ChartProps, type FeedbackProps, type MetricProps } from "./presentation-contract.js";
export { updateSignedPresentation } from "./presentation-contract.js";

const actionSchema = z.array(z.strictObject({
  id: z.string().regex(/^[A-Za-z0-9_-]{1,64}$/),
  label: z.string().min(1).max(120),
  reference: z.string().regex(/^[0-9a-f]{64}$/),
})).max(32);
export const answerRegistry = {
  Answer: ({ element, children }: ComponentRenderProps<{ text: string }>) => (
    <>
      <output aria-live="polite">{element.props.text}</output>
      {children}
    </>
  ),
};

const registry = {
  BarChart: ({ element: { props } }: ComponentRenderProps<ChartProps>) => {
    const maximum = Math.max(1, ...props.series.map(({ value }) => value));
    return (
      <figure className="fg-bar-chart">
        <figcaption>{props.title}</figcaption>
        <ul>
          {props.series.map(({ label, value }, index) => (
            <li key={index}>
              <span>{label}</span>
              <meter aria-hidden="true" min={0} max={maximum} value={value} />
              <span>{String(value)} {props.unit}</span>
            </li>
          ))}
        </ul>
      </figure>
    );
  },
  KPI: ({ element: { props } }: ComponentRenderProps<MetricProps>) => (
    <div className="fg-metric">
      <dl><dt>{props.label}</dt><dd>{props.value}</dd></dl>
      {props.detail && <p>{props.detail}</p>}
    </div>
  ),
  PresentationState: ({ element: { props } }: ComponentRenderProps<FeedbackProps>) => (
    <div className="fg-feedback" data-kind={props.kind} role={props.kind === "error" ? "alert" : "status"}>
      <strong>{props.title}</strong>
      {props.detail && <p>{props.detail}</p>}
    </div>
  ),
  ...answerRegistry,
  ...recordDetailRegistry,
  ...recordTableRegistry,
  Stack: ({ element, children }: ComponentRenderProps<{ gap?: string }>) => (
    <div className="fg-stack" data-gap={element.props.gap}>{children}</div>
  ),
  Grid: ({ element, children }: ComponentRenderProps<{ gap?: string; columns?: number }>) => (
    <div className="fg-grid" data-gap={element.props.gap} data-columns={element.props.columns ?? 2}>{children}</div>
  ),
  Card: ({ element, children }: ComponentRenderProps<{ title?: string; description?: string }>) => (
    <section className="fg-card" aria-label={element.props.title}>
      {element.props.title && <h2>{element.props.title}</h2>}
      {element.props.description && <p>{element.props.description}</p>}
      {children}
    </section>
  ),
  Heading: ({ element }: ComponentRenderProps<{ text: string; level?: 2 | 3 | 4 }>) => {
    const Tag = ({ 2: "h2", 3: "h3", 4: "h4" } as const)[element.props.level ?? 2];
    return <Tag>{element.props.text}</Tag>;
  },
  StatusBadge: ({ element }: ComponentRenderProps<{ label: string; tone?: string }>) => (
    <span className="fg-badge" data-tone={element.props.tone}>{element.props.label}</span>
  ),
};

export function FastgenticSignedPresentation({
  spec,
  patches,
  actions,
  onAction,
  theme,
  accent,
}: {
  spec: unknown;
  patches?: unknown;
  theme?: "light" | "dark" | "system";
  accent?: "indigo" | "teal";
  actions?: unknown;
  onAction?: (reference: string) => Promise<void>;
}) {
  const [pending, setPending] = useState(false);
  const [used, setUsed] = useState<string>();
  const [failed, setFailed] = useState(false);
  const offered = actionSchema.safeParse(actions ?? []);
  const view = updateSignedPresentation(spec, patches);
  if (!view) return <p role="alert">Unsupported presentation.</p>;
  const signedTheme = signedPresentationTheme(spec);
  return (
    <JSONUIProvider registry={registry}>
      <div className="fg-presentation" data-theme={theme ?? signedTheme?.mode ?? "system"} data-accent={accent ?? signedTheme?.accent ?? "indigo"}>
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
      </div>
    </JSONUIProvider>
  );
}
