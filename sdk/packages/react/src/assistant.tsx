import { useState } from "react";
import { z } from "zod";
const label = z.string().trim().min(1).max(120);
const reference = z.string().regex(/^[A-Za-z0-9_-]{1,160}$/);
export const chatSchema = z.strictObject({
  component: z.literal("AgentChat@1"),
  title: label,
  prompt: label,
  sendLabel: label,
  userLabel: label,
  agentLabel: label,
  maxLength: z.number().int().min(1).max(4096),
  action: z.string().regex(/^[a-z][a-z0-9_]{0,63}$/),
});
const turns = z
  .array(
    z.strictObject({
      execution: reference,
      question: z.string().min(1).max(4096),
      answer: z.string().min(1).max(16000),
    }),
  )
  .max(16)
  .refine(
    (items) => new Set(items.map((t) => t.execution)).size === items.length,
  );
export function FastgenticAgentChat({
  spec,
  messages,
  commands,
  busy = false,
}: {
  spec: unknown;
  messages: unknown;
  commands: Readonly<Record<string, (text: string) => void>>;
  busy?: boolean;
}) {
  const [question, setQuestion] = useState("");
  const view = chatSchema.safeParse(spec),
    history = turns.safeParse(messages);
  if (
    !view.success ||
    !history.success ||
    !Object.hasOwn(commands, view.data.action) ||
    typeof commands[view.data.action] !== "function"
  )
    return <p role="alert">Unsupported conversation.</p>;
  const { title, prompt, sendLabel, userLabel, agentLabel, maxLength, action } =
    view.data;
  const allowed = !busy && !!question.trim() && question.length <= maxLength;
  return (
    <section aria-label={title}>
      <div role="log" aria-label={title} aria-live="polite">
        {history.data.map((t) => (
          <div key={t.execution}>
            <p>
              <strong>{userLabel}</strong> {t.question}
            </p>
            <p>
              <strong>{agentLabel}</strong> {t.answer}
            </p>
          </div>
        ))}
      </div>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (allowed) commands[action]!(question.trim());
        }}
      >
        <label>
          {prompt}
          <textarea
            required
            maxLength={maxLength}
            value={question}
            onChange={(e) => setQuestion(e.target.value)}
          />
        </label>
        <button disabled={!allowed}>{sendLabel}</button>
      </form>
    </section>
  );
}
export const executionStatusSchema = z.strictObject({
  component: z.literal("ExecutionStatus@1"),
  title: label,
});
const state = z.strictObject({
  execution: reference,
  revision: z.number().int().min(0).max(Number.MAX_SAFE_INTEGER),
  status: z.enum([
    "runnable",
    "running",
    "waiting",
    "completed",
    "cancelled",
    "failed",
  ]),
});
export function FastgenticExecutionStatus({
  spec,
  record,
}: {
  spec: unknown;
  record: unknown;
}) {
  const view = executionStatusSchema.safeParse(spec),
    value = state.safeParse(record);
  if (!view.success || !value.success)
    return <p role="alert">Execution status unavailable.</p>;
  return (
    <section aria-label={view.data.title}>
      <p>
        {value.data.status} · revision {value.data.revision} ·{" "}
        <code>{value.data.execution}</code>
      </p>
    </section>
  );
}
