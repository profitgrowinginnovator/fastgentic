import { FastgenticDynamicForm } from "./form.js";
import { PresentationSourcesContext, sourcedRegistry, type PresentationSource } from "./presentation-sources.js";
import { createContext, useContext, useRef, useState } from "react";
import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { recordDetailRegistry } from "./records.js";
import type { FastgenticClient } from "@fastgentic/client";
import { type RecordRowNavigation, FastgenticConversationTable, FastgenticPagedRecordTable, recordTableRegistry } from "./table.js";

import { presentationActionSchema, type OfferedAction, signedPresentationTheme, updateSignedPresentation, type ChartProps, type FeedbackProps, type MetricProps, type PagedTableProps, type ActionButtonProps } from "./presentation-contract.js";
export { updateSignedPresentation } from "./presentation-contract.js";

type ActionControls = {
  offered: Map<string, OfferedAction>;
  disabled: (reference: string) => boolean;
  submit: (reference: string, text?: string) => Promise<void>;
};
const ActionContext = createContext<ActionControls | null>(null);

function IssuedActionButton({ actionId, confirmation, emphasis, disclosure }: ActionButtonProps) {
  const context = useContext(ActionContext);
  const action = context?.offered.get(actionId);
  if (!context || !action) return null;
  const signing = action.sandbox_document;
  const confirmationLabel = signing ? "I intend to sign this sandbox document" : confirmation;
  if (action.form && confirmationLabel) return <p role="alert">Unsupported confirmation.</p>;
  const content = action.form ? (
    <FastgenticDynamicForm key={action.reference} spec={action.form} initial={{}}
      busy={context.disabled(action.reference)}
      commands={{[action.id]: values => void context.submit(action.reference, JSON.stringify(values))}} />
  ) : confirmationLabel || action.text_input ? (
    <form key={JSON.stringify([action.reference, action.label, confirmationLabel, signing])}
      className="fg-confirmation" onSubmit={(event) => {
      event.preventDefault();
      const values = new FormData(event.currentTarget);
      const text = values.get("action-text");
      if ((!confirmationLabel || values.get("confirm") === "yes") &&
          (signing || !action.text_input || (typeof text === "string" && text.trim() &&
            new TextEncoder().encode(text).length <= action.text_input.max_length))) {
        void context.submit(action.reference, typeof text === "string" ? text : undefined);
      }
    }}>
      {signing && <section aria-label="Sandbox document">
        <h3>Sandbox document</h3><pre className="fg-signing-document">{signing}</pre>
      </section>}
      {!signing && action.text_input && (
        <label className="fg-action-field">{action.text_input.label}
          <input name="action-text" type="text" maxLength={action.text_input.max_length} required
            onChange={({ currentTarget }) => {
              const length = new TextEncoder().encode(currentTarget.value).length;
              currentTarget.setCustomValidity(
                !currentTarget.value.trim() ? "Enter a value." :
                  length > (action.text_input?.max_length ?? 0) ? "Use shorter text." : "",
              );
            }} />
        </label>
      )}
      {confirmationLabel && <label><input name="confirm" type="checkbox" value="yes" required />{confirmationLabel}</label>}
      <button type="submit" data-emphasis={emphasis} disabled={context.disabled(action.reference)}>{action.label}</button>
    </form>
  ) : (
    <button type="button" data-emphasis={emphasis} disabled={context.disabled(action.reference)}
      onClick={() => void context.submit(action.reference)}>
      {action.label}
    </button>
  );
  return disclosure ? (
    <details className="fg-action-disclosure" key={action.reference}>
      <summary>{disclosure}</summary>
      {content}
    </details>
  ) : content;
}

async function signSandboxDocument(document: string, reference: string) {
  const encoder = new TextEncoder();
  const hex = (data: ArrayBuffer) => Array.from(
    new Uint8Array(data), byte => byte.toString(16).padStart(2, "0"),
  ).join("");
  const digest = hex(await crypto.subtle.digest("SHA-256", encoder.encode(document)));
  const keys = await crypto.subtle.generateKey("Ed25519", false, ["sign", "verify"]);
  const message = encoder.encode(`fastgentic-sandbox-signature-v1:${digest}:${reference}`);
  return JSON.stringify({
    digest,
    reference,
    public_key: hex(await crypto.subtle.exportKey("raw", keys.publicKey)),
    signature: hex(await crypto.subtle.sign("Ed25519", keys.privateKey, message)),
  });
}

export const answerRegistry = {
  Answer: ({ element, children }: ComponentRenderProps<{ text: string }>) => (
    <>
      <output aria-live="polite">{element.props.text}</output>
      {children}
    </>
  ),
};

type ConversationBinding = {
  client: Pick<FastgenticClient, "conversation">;
  id: string;
  applicationDigest: string;
  sessionGeneration: string;
};
const ConversationContext = createContext<ConversationBinding | undefined>(undefined);

function ConversationTable({ element }: ComponentRenderProps<{ title: string }>) {
  const binding = useContext(ConversationContext);
  if (!binding) return <p role="status">Conversation history unavailable.</p>;
  return <FastgenticConversationTable
    key={JSON.stringify([binding.id, binding.applicationDigest, binding.sessionGeneration])}
    client={binding.client} conversation={binding.id} applicationDigest={binding.applicationDigest}
    title={element.props.title}
  />;
}

type PageSource = {
  sessionGeneration: string;
  read: (after: number | null, signal: AbortSignal) => Promise<{ rows: unknown[]; next: number | null }>;
};
const PageSourcesContext = createContext<ReadonlyMap<string, PageSource> | undefined>(undefined);

function PagedTable({ element }: ComponentRenderProps<PagedTableProps>) {
  const { source, ...spec } = element.props;
  const binding = useContext(PageSourcesContext)?.get(source);
  if (!binding) return <p role="status">Record pages unavailable.</p>;
  return <FastgenticPagedRecordTable key={JSON.stringify([source, binding.sessionGeneration])}
    spec={{ component: "RecordTable@1", ...spec }} read={binding.read} />;
}

const RowNavigationContext = createContext<RecordRowNavigation | undefined>(undefined);

// A task must resolve to one signed row in this presentation. Repeated ids
// across tables remain read-only, even if a host supplied a matching offer.
function uniqueRowTargets(elements: Record<string, { type: string; props: Record<string, unknown> }>, offers?: RecordRowNavigation) {
  if (!offers?.size) return undefined;
  const targets = new Map(offers);
  const seen = new Set<string>();
  for (const element of Object.values(elements)) {
    if (element.type !== "RecordTable") continue;
    for (const { id, cells } of element.props.rows as { id: string; cells: string[] }[]) {
      const offer = targets.get(id);
      if (seen.has(id) || (offer?.actions && !cells.includes(offer.label))) targets.delete(id);
      seen.add(id);
    }
  }
  return targets;
}

const registry = {
  ...sourcedRegistry,
  ConversationTable,
  PagedTable,
  Accordion: ({ element, children }: ComponentRenderProps<{ title: string }>) => (
    <details className="fg-disclosure">
      <summary>{element.props.title}</summary>
      {children}
    </details>
  ),
  ActionButton: ({ element }: ComponentRenderProps<ActionButtonProps>) => (
    <IssuedActionButton {...element.props} />
  ),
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
  RecordTable: (props: Parameters<typeof recordTableRegistry.RecordTable>[0]) => (
    <recordTableRegistry.RecordTable {...props} navigation={useContext(RowNavigationContext)} />
  ),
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
  conversation,
  pageSources,
  rowNavigation,
  controlsOnly,
  sources,
}: {
  spec: unknown;
  patches?: unknown;
  theme?: "light" | "dark" | "system";
  accent?: "indigo" | "teal";
  actions?: unknown;
  conversation?: ConversationBinding;
  rowNavigation?: RecordRowNavigation;
  controlsOnly?: boolean;
  pageSources?: ReadonlyMap<string, PageSource>;
  sources?: ReadonlyMap<string, PresentationSource>;
  onAction?: (reference: string, text?: string) => Promise<void>;
}) {
  const [pending, setPending] = useState(false);
  const submitted = useRef(new Set<string>());
  const active = useRef(false);
  const [failed, setFailed] = useState(false);
  const offered = presentationActionSchema.safeParse(actions ?? []);
  const view = updateSignedPresentation(spec, patches);
  if (!view) return <p role="alert">Unsupported presentation.</p>;
  const signedTheme = signedPresentationTheme(spec);
  const issued = new Map<string, OfferedAction>();
  if (onAction && offered.success) {
    const references = new Set<string>();
    for (const action of offered.data) {
      if (issued.has(action.id) || references.has(action.reference)) {
        issued.clear();
        break;
      }
      references.add(action.reference);
      issued.set(action.id, action);
    }
  }
  const placed = new Set(Object.values(view.elements)
    .filter((element) => element.type === "ActionButton")
    .map((element) => element.props.actionId));
  const controls: ActionControls = {
    offered: issued,
    disabled: (reference) => pending || submitted.current.has(reference),
    async submit(reference, text) {
      if (!onAction || active.current || submitted.current.has(reference)) return;
      active.current = true;
      submitted.current.add(reference);
      if (submitted.current.size > 64) {
        const oldest = submitted.current.values().next().value;
        if (oldest !== undefined) submitted.current.delete(oldest);
      }
      setPending(true);
      setFailed(false);
      try {
        const action = [...issued.values()].find(offer => offer.reference === reference);
        if (!action) throw new Error("Action offer unavailable");
        const submittedText = action.sandbox_document
          ? await signSandboxDocument(action.sandbox_document, reference)
          : text;
        await onAction(reference, submittedText);
      } catch {
        setFailed(true);
      } finally {
        active.current = false;
        setPending(false);
      }
    },
  };
  return (
    <JSONUIProvider registry={registry}>
      <ActionContext.Provider value={controls}>
        <div className="fg-presentation"
          data-theme={theme ?? signedTheme?.mode ?? "system"}
          data-accent={accent ?? signedTheme?.accent ?? "indigo"}>
          <ConversationContext.Provider value={conversation}>
            <PageSourcesContext.Provider value={pageSources}>
              <PresentationSourcesContext.Provider value={sources}>
                <RowNavigationContext.Provider value={uniqueRowTargets(view.elements, rowNavigation)}>
                  {controlsOnly ? (
                    <div className="fg-row-decisions">
                      {Object.values(view.elements).filter(e => e.type === "ActionButton")
                        .sort((a, b) => Number(b.props.emphasis === "primary") - Number(a.props.emphasis === "primary"))
                        .map(e => {
                        const props = e.props as ActionButtonProps;
                        return <IssuedActionButton key={props.actionId} {...props} />;
                      })}
                    </div>
                  ) : <Renderer spec={view} registry={registry} />}
                </RowNavigationContext.Provider>
              </PresentationSourcesContext.Provider>
            </PageSourcesContext.Provider>
          </ConversationContext.Provider>
          {placed.size === 0 && [...issued.keys()].map((id) => (
            <IssuedActionButton key={id} actionId={id} />
          ))}
          {failed && <p role="alert">Action could not be confirmed. Refresh the execution before trying again.</p>}
        </div>
      </ActionContext.Provider>
    </JSONUIProvider>
  );
}
