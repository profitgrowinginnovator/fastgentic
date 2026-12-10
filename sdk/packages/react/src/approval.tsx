import { useState } from "react";
import { z } from "zod";
import { FastgenticTaskActions, taskActionsSchema } from "./actions.js";
export const approvalPanelSchema = z
  .strictObject({
    component: z.literal("ApprovalPanel@1"),
    label: taskActionsSchema.shape.label,
    noteLabel: z.string().trim().min(1).max(100),
    maxLength: z.number().int().min(1).max(2048),
    items: taskActionsSchema.shape.items,
  })
  .refine((s) => new Set(s.items.map((i) => i.action)).size === s.items.length);
export function FastgenticApprovalPanel({
  spec,
  commands,
  busy = false,
  ready = true,
}: {
  spec: unknown;
  commands: Readonly<Record<string, (note: string) => void>>;
  busy?: boolean;
  ready?: boolean;
}) {
  const parsed = approvalPanelSchema.safeParse(spec);
  const [note, setNote] = useState("");
  if (
    !parsed.success ||
    !parsed.data.items.every(
      (i) =>
        Object.hasOwn(commands, i.action) &&
        typeof commands[i.action] === "function",
    )
  )
    return <p role="alert">Unsupported review actions.</p>;
  const { label, noteLabel, maxLength, items } = parsed.data;
  const reason = note.trim();
  const actions = Object.fromEntries(
    items.map(({ action }) => [
      action,
      () => {
        if (ready && !busy && reason && note.length <= maxLength)
          commands[action]!(reason);
      },
    ]),
  );
  return (
    <section aria-label={label}>
      <label>
        {noteLabel}
        <input
          value={note}
          maxLength={maxLength}
          disabled={busy}
          onChange={(e) => setNote(e.target.value)}
        />
      </label>
      <FastgenticTaskActions
        spec={{ component: "TaskActions@1", label, items }}
        commands={actions}
        busy={busy || !ready || !reason || note.length > maxLength}
      />
    </section>
  );
}
