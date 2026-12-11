import { z } from "zod";
import { FastgenticTaskActions } from "./actions.js";
const label = z.string().trim().min(1).max(120);
const action = z.string().regex(/^[a-z][a-z0-9_]{0,63}$/);
const ref = z.string().regex(/^[A-Za-z0-9_-]{1,160}$/);
const entry = z.strictObject({
  task: ref,
  revision: z.number().int().nonnegative().max(Number.MAX_SAFE_INTEGER),
  action,
});
export const taskDetailSchema = z.strictObject({
  component: z.literal("TaskDetail@1"),
  title: label,
  status: label,
});
export function FastgenticTaskDetail({
  spec,
  task,
  revision,
}: {
  spec: unknown;
  task: string;
  revision: number;
}) {
  const presentation = taskDetailSchema.safeParse(spec);
  if (
    !presentation.success ||
    !ref.safeParse(task).success ||
    !Number.isSafeInteger(revision) ||
    revision < 0
  )
    return <p role="alert">Invalid task detail.</p>;
  return (
    <>
      <p>
        {presentation.data.title} · <samp>{task}</samp>
      </p>
      <p>
        {presentation.data.status} · revision {revision}
      </p>
    </>
  );
}
export const humanTaskInboxSchema = z
  .strictObject({
    component: z.literal("HumanTaskInbox@1"),
    title: label,
    taskLabel: label,
    empty: label,
    actions: z
      .array(z.strictObject({ id: action, label, status: label }))
      .min(1)
      .max(8),
  })
  .refine((s) => new Set(s.actions.map((a) => a.id)).size === s.actions.length);
export function FastgenticHumanTaskInbox({
  spec,
  tasks,
  commands,
  busy = false,
}: {
  spec: unknown;
  tasks: unknown;
  commands: Readonly<
    Record<string, (task: { task: string; revision: number }) => void>
  >;
  busy?: boolean;
}) {
  const presentation = humanTaskInboxSchema.safeParse(spec),
    rows = z.array(entry).max(32).safeParse(tasks);
  if (
    !presentation.success ||
    !rows.success ||
    new Set(rows.data.map((row) => row.task)).size !== rows.data.length
  )
    return <p role="alert">Unsupported task inbox.</p>;
  const s = presentation.data,
    actions = new Map(s.actions.map((a) => [a.id, a]));
  if (
    rows.data.some(
      (row) =>
        !actions.has(row.action) ||
        !Object.hasOwn(commands, row.action) ||
        typeof commands[row.action] !== "function",
    )
  )
    return <p role="alert">Unsupported task action.</p>;
  return (
    <section aria-label={s.title} aria-busy={busy}>
      {rows.data.length === 0 ? (
        <p>{s.empty}</p>
      ) : (
        <ul>
          {rows.data.map((row) => {
            const a = actions.get(row.action)!;
            return (
              <li key={row.task}>
                <FastgenticTaskDetail
                  spec={{
                    component: "TaskDetail@1",
                    title: s.taskLabel,
                    status: a.status,
                  }}
                  task={row.task}
                  revision={row.revision}
                />
                <FastgenticTaskActions
                  spec={{
                    component: "TaskActions@1",
                    label: s.taskLabel,
                    items: [{ action: a.id, label: a.label }],
                  }}
                  busy={busy}
                  commands={{
                    [a.id]: () =>
                      commands[a.id]({
                        task: row.task,
                        revision: row.revision,
                      }),
                  }}
                />
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
