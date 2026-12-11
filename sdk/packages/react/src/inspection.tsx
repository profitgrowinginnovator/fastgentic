import { useEffect, useState } from "react";
import type { EffectInspection } from "@fastgentic/client";
import { useFastgentic } from "./hooks.js";
import { z } from "zod";
const text = z.string().min(1).max(1024);
export const executionDetailSchema = z.strictObject({
  component: z.literal("ExecutionDetail@1"),
  title: z.string().min(1).max(120),
});
const snapshot = z.strictObject({
  execution: text,
  revision: z.number().int().min(0).max(Number.MAX_SAFE_INTEGER),
  effects: z
    .array(z.strictObject({ id: text, target: text, state: text }))
    .max(2048)
    .refine((rows) =>
      rows.every((row, i) => i === 0 || row.id > rows[i - 1]!.id),
    ),
});
export function FastgenticExecutionDetail({
  spec,
  value,
}: {
  spec: unknown;
  value: unknown;
}) {
  const view = executionDetailSchema.safeParse(spec),
    data = snapshot.safeParse(value);
  if (!view.success || !data.success)
    return <p role="alert">Invalid execution inspection.</p>;
  return (
    <section aria-label={view.data.title}>
      <h3>{view.data.title}</h3>
      <dl>
        <dt>Execution</dt>
        <dd>{data.data.execution}</dd>
        <dt>Revision</dt>
        <dd>{data.data.revision}</dd>
      </dl>
      <p>
        Persisted effect journal. A receipt does not establish business success.
      </p>
      <p>Duration, model tokens and cost: unavailable.</p>
      {data.data.effects.some((effect) =>
        ["intent", "unknown"].includes(effect.state),
      ) && (
        <p role="status">
          An effect has no confirmed receipt. Its outcome requires authoritative
          reconciliation; do not retry the business action blindly.
        </p>
      )}
      {data.data.effects.length ? (
        <table>
          <caption>Recorded effects</caption>
          <thead>
            <tr>
              <th scope="col">Effect</th>
              <th scope="col">Target</th>
              <th scope="col">Journal state</th>
            </tr>
          </thead>
          <tbody>
            {data.data.effects.map((e) => (
              <tr key={e.id}>
                <td>{e.id}</td>
                <td>{e.target}</td>
                <td>{e.state}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p>No recorded effects.</p>
      )}
    </section>
  );
}

/** Authenticated on-demand inspection. Client/execution changes hide the old snapshot immediately. */
export function FastgenticExecutionInspector({
  spec,
  execution,
}: {
  spec: unknown;
  execution: string;
}) {
  const client = useFastgentic();
  const [refresh, setRefresh] = useState(0);
  const [result, setResult] = useState<{
    client: typeof client;
    execution: string;
    refresh: number;
    value?: EffectInspection;
    error?: boolean;
  } | null>(null);
  const valid = executionDetailSchema.safeParse(spec).success;
  useEffect(() => {
    if (!valid) return;
    const controller = new AbortController();
    // Bound the entire read, including all pages, separately from per-request limits.
    const timer = setTimeout(() => controller.abort(), 30000);
    const key = { client, execution, refresh };
    void client.inspectEffects(execution, controller.signal).then(
      (value) => {
        clearTimeout(timer);
        if (!controller.signal.aborted) setResult({ ...key, value });
      },
      () => {
        clearTimeout(timer);
        if (!controller.signal.aborted) setResult({ ...key, error: true });
      },
    );
    const expired = () => setResult({ ...key, error: true });
    controller.signal.addEventListener("abort", expired, { once: true });
    return () => {
      clearTimeout(timer);
      controller.signal.removeEventListener("abort", expired);
      controller.abort();
    };
  }, [client, execution, refresh, valid]);
  if (!valid) return <p role="alert">Invalid execution inspection.</p>;
  const current =
    result?.client === client &&
    result.execution === execution &&
    result.refresh === refresh
      ? result
      : null;
  return (
    <div>
      <button type="button" onClick={() => setRefresh((r) => r + 1)}>
        Refresh inspection
      </button>
      {current?.value ? (
        <FastgenticExecutionDetail spec={spec} value={current.value} />
      ) : current?.error ? (
        <p role="alert">Execution inspection unavailable. Refresh to retry.</p>
      ) : (
        <p role="status">Loading execution inspection…</p>
      )}
    </div>
  );
}
