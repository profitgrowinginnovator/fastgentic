import { useMemo, useState } from "react";
import { z } from "zod";
const text = z.string().min(1).max(1024);
const count = z.number().int().min(0).max(Number.MAX_SAFE_INTEGER);
const status = z.enum([
  "runnable",
  "running",
  "waiting",
  "completed",
  "failed",
  "cancelled",
]);
const spec = <T extends string>(name: T) =>
  z.strictObject({
    component: z.literal(name),
    title: z.string().min(1).max(120),
  });
export const executionGraphSchema = spec("ExecutionGraph@1");
export const traceTimelineSchema = spec("TraceTimeline@1");
export const artifactInspectorSchema = spec("ArtifactInspector@1");
export const protocolInspectorSchema = spec("ProtocolInspector@1");
export const metricsSummarySchema = spec("MetricsSummary@1");
export const executionNodeSchema = z.strictObject({
  id: text,
  parent: text.nullable(),
  trace: text,
  application_digest: z.string().regex(/^[a-f0-9]{64}$/),
  route: text,
  contract: text,
  capability: text,
  status,
  revision: count,
  attempt: count,
  checkpoint_present: z.boolean(),
  deadline: count.nullable(),
  subscription: text.nullable(),
  event_cursor: count,
  error_code: z.string().min(1).max(80).nullable().optional(),
  error_retryable: z.boolean().nullable().optional(),
});
const nodes = z
  .array(executionNodeSchema)
  .max(256)
  .refine((rows) => new Set(rows.map((r) => r.id)).size === rows.length);
export function FastgenticExecutionGraph({
  spec: input,
  value,
  onSelect,
}: {
  spec: unknown;
  value: unknown;
  onSelect?: (id: string) => void;
}) {
  const view = executionGraphSchema.safeParse(input),
    data = nodes.safeParse(value);
  const [search, setSearch] = useState(""),
    [state, setState] = useState("all");
  const rows = useMemo(
    () =>
      data.success
        ? data.data.filter(
            (n) =>
              (state === "all" || n.status === state) &&
              [n.id, n.route, n.capability, n.trace].some((v) =>
                v.toLowerCase().includes(search.toLowerCase()),
              ),
          )
        : [],
    [value, search, state],
  );
  if (!view.success || !data.success)
    return <p role="alert">Invalid execution graph.</p>;
  return (
    <section aria-label={view.data.title}>
      <h3>{view.data.title}</h3>
      <label>
        Search executions{" "}
        <input
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          maxLength={120}
        />
      </label>
      <label>
        Execution state{" "}
        <select
          aria-label="Execution state"
          value={state}
          onChange={(e) => setState(e.target.value)}
        >
          <option value="all">All states</option>
          {status.options.map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
      </label>
      <p>
        {rows.length} matching executions in the loaded page. Parent IDs refer
        to authorised executions; a parent may be on another page.
      </p>
      <div
        style={{ overflowX: "auto" }}
        tabIndex={0}
        role="region"
        aria-label="Scrollable execution relationships"
      >
        <table style={{ minWidth: 880 }}>
          <caption>Persisted execution relationships</caption>
          <thead>
            <tr>
              {[
                "Execution",
                "Parent",
                "Capability",
                "State",
                "Revision",
                "Attempts",
                "Checkpoint",
                "Wait",
              ].map((t) => (
                <th key={t} scope="col">
                  {t}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((n) => (
              <tr key={n.id}>
                <td>
                  {onSelect ? (
                    <button type="button" onClick={() => onSelect(n.id)}>
                      {n.id}
                    </button>
                  ) : (
                    n.id
                  )}
                </td>
                <td>{n.parent ?? "Unavailable"}</td>
                <td>
                  {n.route} · {n.capability}
                </td>
                <td>{n.status}</td>
                <td>{n.revision}</td>
                <td>{n.attempt}</td>
                <td>{n.checkpoint_present ? "Present" : "Absent"}</td>
                <td>{n.subscription ?? "None recorded"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!rows.length && <p>No matching executions.</p>}
    </section>
  );
}
const events = z
  .array(
    z.strictObject({
      id: text,
      kind: text,
      revision: count,
      timestamp: z.string().datetime().nullable(),
    }),
  )
  .max(256);
export function FastgenticTraceTimeline({
  spec: input,
  value,
}: {
  spec: unknown;
  value: unknown;
}) {
  const view = traceTimelineSchema.safeParse(input),
    data = events.safeParse(value);
  if (!view.success || !data.success)
    return <p role="alert">Invalid trace timeline.</p>;
  return (
    <section aria-label={view.data.title}>
      <h3>{view.data.title}</h3>
      <ol>
        {data.data.map((e) => (
          <li key={e.id}>
            {e.kind} · revision {e.revision} ·{" "}
            {e.timestamp ?? "Timestamp unavailable"} <code>{e.id}</code>
          </li>
        ))}
      </ol>
      {!data.data.length && <p>No authorised events loaded.</p>}
    </section>
  );
}
const artifact = z.strictObject({
  application_digest: z.string().regex(/^[a-f0-9]{64}$/),
  definition_sha256: z.string().regex(/^[a-f0-9]{64}$/),
  verified: z.literal(true),
  profile: text,
  capabilities: z.array(text).max(256),
});
export function FastgenticArtifactInspector({
  spec: input,
  value,
  onDownload,
}: {
  spec: unknown;
  value: unknown;
  onDownload?: () => void;
}) {
  const view = artifactInspectorSchema.safeParse(input),
    data = artifact.safeParse(value);
  if (!view.success || !data.success)
    return <p role="alert">Verified artifact metadata unavailable.</p>;
  return (
    <section aria-label={view.data.title}>
      <h3>{view.data.title}</h3>
      <dl>
        <dt>Application SHA-256</dt>
        <dd>{data.data.application_digest}</dd>
        <dt>Canonical definition SHA-256</dt>
        <dd>{data.data.definition_sha256}</dd>
        <dt>Signature</dt>
        <dd>Verified</dd>
        <dt>Infrastructure profile</dt>
        <dd>{data.data.profile}</dd>
      </dl>
      <ul>
        {data.data.capabilities.map((c) => (
          <li key={c}>{c}</li>
        ))}
      </ul>
      {onDownload && (
        <button type="button" onClick={onDownload}>
          Download canonical definition
        </button>
      )}
    </section>
  );
}
const protocols = z
  .array(
    z.strictObject({
      id: text,
      protocol: z.enum(["MCP", "A2A", "AG-UI", "HTTP"]),
      version: text,
      method: text,
      peer: text,
      execution: text.nullable(),
      status: count.nullable(),
      duration_ms: z.number().nonnegative().nullable(),
    }),
  )
  .max(256);
export function FastgenticProtocolInspector({
  spec: input,
  value,
}: {
  spec: unknown;
  value: unknown;
}) {
  const view = protocolInspectorSchema.safeParse(input),
    data = protocols.safeParse(value);
  if (!view.success || !data.success)
    return <p role="alert">Invalid protocol inspection.</p>;
  return (
    <section aria-label={view.data.title}>
      <h3>{view.data.title}</h3>
      <ul>
        {data.data.map((p) => (
          <li key={p.id}>
            {p.protocol} {p.version} · {p.method} · {p.peer} · status{" "}
            {p.status ?? "Unavailable"} ·{" "}
            {p.duration_ms === null
              ? "Duration unavailable"
              : p.duration_ms + " ms"}{" "}
            · {p.execution ?? "Execution correlation unavailable"}
          </li>
        ))}
      </ul>
      {!data.data.length && <p>No authorised protocol traffic loaded.</p>}
    </section>
  );
}
const metrics = z
  .array(
    z.strictObject({
      name: text,
      unit: z.enum(["ms", "tokens", "GBP", "count"]),
      value: z.number().finite().nonnegative().nullable(),
      samples: count,
      source: z.enum(["persisted", "transient"]),
    }),
  )
  .max(32);
export function FastgenticMetricsSummary({
  spec: input,
  value,
}: {
  spec: unknown;
  value: unknown;
}) {
  const view = metricsSummarySchema.safeParse(input),
    data = metrics.safeParse(value);
  if (!view.success || !data.success)
    return <p role="alert">Invalid metrics summary.</p>;
  return (
    <section aria-label={view.data.title}>
      <h3>{view.data.title}</h3>
      <dl>
        {data.data.map((m, i) => (
          <div key={i}>
            <dt>{m.name}</dt>
            <dd>
              {m.value === null
                ? "Unavailable"
                : m.value.toLocaleString(undefined, {
                    maximumFractionDigits: 2,
                  }) +
                  " " +
                  m.unit}{" "}
              · {m.samples} samples · {m.source}
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
