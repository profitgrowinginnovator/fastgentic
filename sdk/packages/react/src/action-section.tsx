import { createContext, useContext, useState } from "react";
import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { z } from "zod";
import { FastgenticTaskActions } from "./actions.js";
import { FastgenticFileUpload, fileUploadSchema } from "./upload.js";

const label = z.string().trim().min(1).max(100);
export const actionSectionSchema = z.strictObject({
  component: z.literal("ActionSection@1"),
  title: label,
  empty: label,
  refresh: label,
  refreshOnReturn: z.boolean().optional(),
  upload: z
    .strictObject({
      control: fileUploadSchema.refine(
        (control) =>
          control.maxBytes <= 256 * 1024 &&
          control.extensions.every((ext) => ext === ".pmd"),
      ),
      submit: label,
      requests: z
        .array(z.strictObject({ id: z.string().min(1).max(128), title: label }))
        .max(32)
        .refine(
          (list) => new Set(list.map((item) => item.id)).size === list.length,
        ),
    })
    .optional(),
});
export type ActionSectionOptions = {
  /** Revision of the completed read that supplied these offers. */
  revision: number;
  spec: z.infer<typeof actionSectionSchema>;
  offers: {
    title?: string;
    label: string;
    summary?: string;
    open: () => void;
  }[];
  refresh?: () => void;
  missing?: boolean;
};
type Bindings = ActionSectionOptions & {
  upload?: {
    requestId: string;
    select: (file?: File) => void;
    submit: () => void;
    selected: boolean;
    receipt: string;
    error: string;
  };
  busy: boolean;
};
// Slots refer only to validated offers in the active workspace. No callback or route comes from presentation data.
const Context = createContext<Bindings | null>(null);
function Command({
  label,
  run,
  disabled,
}: {
  label: string;
  run: () => void;
  disabled: boolean;
}) {
  return (
    <FastgenticTaskActions
      spec={{
        component: "TaskActions@1",
        label,
        items: [{ action: "invoke", label }],
      }}
      commands={{ invoke: run }}
      busy={disabled}
    />
  );
}
const registry = {
  ActionSection: ({ children }: ComponentRenderProps) => {
    const data = useContext(Context)!;
    const { spec, refresh, busy, offers, upload, missing } = data;
    const count = offers.length + Number(!!upload && !upload.receipt);
    return (
      <section className="fg-next" aria-label={spec.title}>
        <header>
          <h2>
            {spec.title}
            {count > 0 && <span aria-hidden="true">{count}</span>}
          </h2>
          {refresh && (
            <Command
              label={spec.refresh}
              run={refresh}
              disabled={busy || !!upload?.selected}
            />
          )}
        </header>
        {children}
        {missing ? (
          <p role="alert">
            Some actions could not be checked. Refresh to try again.
          </p>
        ) : (
          !offers.length && !upload && <p role="status">{spec.empty}</p>
        )}
      </section>
    );
  },
  TaskOffer: ({ element }: ComponentRenderProps<{ slot: number }>) => {
    const { offers, busy, upload } = useContext(Context)!;
    const item = offers[element.props.slot];
    if (!item) return null;
    return (
      <div className="fg-next-item">
        {item.title ? (
          <div>
            <strong>{item.title}</strong>
            {item.summary && (
              <details>
                <summary>Revision details</summary>
                <p>{item.summary}</p>
              </details>
            )}
          </div>
        ) : (
          item.summary && <strong>{item.summary}</strong>
        )}
        <Command
          label={item.label}
          run={item.open}
          disabled={busy || !!upload?.selected}
        />
      </div>
    );
  },
  RequestedFile: () => {
    const { upload, spec, busy } = useContext(Context)!;
    const [generation, reset] = useState(0);
    const config = spec.upload;
    if (!config || !upload) return null;
    const title = config.requests.find((r) => r.id === upload.requestId)?.title;
    return (
      <div className="fg-next-item fg-next-file">
        <div>
          {title && <strong>{title}</strong>}
          {upload.receipt ? (
            <p role="status">Submitted · {upload.receipt}</p>
          ) : (
            <FastgenticFileUpload
              key={generation}
              spec={config.control}
              disabled={busy}
              onSelect={(file) => upload.select(file ?? undefined)}
            />
          )}
          {upload.selected && (
            <Command
              label="Remove file"
              run={() => {
                upload.select();
                reset((n) => n + 1);
              }}
              disabled={busy}
            />
          )}
          {upload.error && <p role="alert">{upload.error}</p>}
        </div>
        {!upload.receipt && (
          <Command
            label={config.submit}
            run={upload.submit}
            disabled={!upload.selected || busy}
          />
        )}
      </div>
    );
  },
};
export function ActionSection(props: Bindings) {
  const parsed = actionSectionSchema.safeParse(props.spec);
  if (!parsed.success || props.offers.length > 12)
    return <p role="alert">Unsupported action section.</p>;
  const elements: Record<
    string,
    { type: string; props: Record<string, number>; children: string[] }
  > = {};
  props.offers.forEach((_, slot) => {
    elements["offer" + slot] = {
      type: "TaskOffer",
      props: { slot },
      children: [],
    };
  });
  if (parsed.data.upload && props.upload)
    elements.upload = { type: "RequestedFile", props: {}, children: [] };
  elements.section = {
    type: "ActionSection",
    props: {},
    children: Object.keys(elements),
  };
  return (
    <Context.Provider value={{ ...props, spec: parsed.data }}>
      <JSONUIProvider registry={registry}>
        <Renderer registry={registry} spec={{ root: "section", elements }} />
      </JSONUIProvider>
    </Context.Provider>
  );
}
