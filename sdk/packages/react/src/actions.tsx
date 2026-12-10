import { createContext, useContext } from "react";
import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { z } from "zod";

const item = z.strictObject({
  action: z.string().regex(/^[a-z][a-z0-9_]{0,63}$/),
  label: z.string().trim().min(1).max(100),
});
export const taskActionsSchema = z
  .strictObject({
    component: z.literal("TaskActions@1"),
    label: z.string().trim().min(1).max(120),
    items: z.array(item).min(1).max(12),
  })
  .refine((s) => new Set(s.items.map((i) => i.action)).size === s.items.length);

type Commands = Readonly<Record<string, () => void>>;
const CommandsContext = createContext<{
  commands: Commands;
  busy: boolean;
} | null>(null);
const registry = {
  TaskActions: ({
    element,
  }: ComponentRenderProps<{
    label: string;
    items: Array<z.infer<typeof item>>;
  }>) => {
    const state = useContext(CommandsContext);
    if (!state) return null;
    return (
      <div role="group" aria-label={element.props.label}>
        {element.props.items.map((i) => (
          <button
            key={i.action}
            type="button"
            disabled={state.busy}
            onClick={() => state.commands[i.action]()}
          >
            {i.label}
          </button>
        ))}
      </div>
    );
  },
};

export function FastgenticTaskActions({
  spec,
  commands,
  busy = false,
}: {
  spec: unknown;
  commands: Commands;
  busy?: boolean;
}) {
  const result = taskActionsSchema.safeParse(spec);
  if (
    !result.success ||
    !result.data.items.every(
      (i) =>
        Object.hasOwn(commands, i.action) &&
        typeof commands[i.action] === "function",
    )
  )
    return <p role="alert">Unsupported task action.</p>;
  const { items, label } = result.data;
  return (
    <CommandsContext.Provider value={{ commands, busy }}>
      <JSONUIProvider registry={registry}>
        <Renderer
          registry={registry}
          spec={{
            root: "actions",
            elements: {
              actions: {
                type: "TaskActions",
                props: { label, items },
                children: [],
              },
            },
          }}
        />
      </JSONUIProvider>
    </CommandsContext.Provider>
  );
}
