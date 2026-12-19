import { useCallback, useEffect, useState } from "react";
import type { FastgenticClient } from "@fastgentic/client";

import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import { z } from "zod";
const field = z.string().regex(/^[a-z][a-z0-9_]{0,63}$/);
const column = z.strictObject({
  field,
  label: z.string().trim().min(1).max(120),
  format: z.enum(["text", "integer", "gbp-pence"]),
});
export const recordTableSchema = z
  .strictObject({
    component: z.literal("RecordTable@1"),
    title: z.string().trim().min(1).max(120),
    key: field,
    columns: z.array(column).min(1).max(16),
  })
  .refine(
    (s) => new Set(s.columns.map((c) => c.field)).size === s.columns.length,
  );
type Grid = {
  title: string;
  headers: string[];
  rows: { id: string; cells: string[] }[];
};
export const recordTableRegistry = {
  RecordTable: ({ element }: ComponentRenderProps<Grid>) => (
    <div className="record-table" role="region" tabIndex={0} aria-label={element.props.title}>
      <table>
        <caption>{element.props.title}</caption>
        <thead>
          <tr>
            {element.props.headers.map((h, i) => (
              <th scope="col" key={i}>
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {element.props.rows.map((r) => (
            <tr key={r.id}>
              {r.cells.map((v, i) => (
                <td key={i}>{v}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  ),
};
const currency = new Intl.NumberFormat("en-GB", {
  style: "currency",
  currency: "GBP",
});
export function FastgenticRecordTable({
  spec,
  records,
}: {
  spec: unknown;
  records: unknown;
}) {
  const parsed = recordTableSchema.safeParse(spec);
  if (!parsed.success || !Array.isArray(records) || records.length > 100)
    return <p role="alert">Unsupported record table.</p>;
  const { title, key, columns } = parsed.data,
    rows: Grid["rows"] = [],
    ids = new Set<string>();
  for (const record of records) {
    if (
      !record ||
      typeof record !== "object" ||
      Array.isArray(record) ||
      !Object.hasOwn(record, key) ||
      !((typeof record[key] === "string" && record[key].length > 0 && record[key].length <= 160)
        || Number.isSafeInteger(record[key])) ||
      ids.has(String(record[key]))
    )
      return <p role="alert">Invalid table row.</p>;
    ids.add(String(record[key]));
    const cells: string[] = [];
    for (const col of columns) {
      const value = record[col.field];
      if (
        !Object.hasOwn(record, col.field) ||
        (col.format === "text"
          ? typeof value !== "string" || value.length > 2000
          : !Number.isSafeInteger(value))
      )
        return <p role="alert">Invalid table field.</p>;
      cells.push(
        col.format === "gbp-pence"
          ? currency.format(value / 100)
          : String(value),
      );
    }
    rows.push({ id: String(record[key]), cells });
  }
  if (!rows.length) return <p role="status">No matching records.</p>;
  return (
    <JSONUIProvider registry={recordTableRegistry}>
      <Renderer
        registry={recordTableRegistry}
        spec={{
          root: "table",
          elements: {
            table: {
              type: "RecordTable",
              props: { title, headers: columns.map((c) => c.label), rows },
              children: [],
            },
          },
        }}
      />
    </JSONUIProvider>
  );
}

export type TablePage<Cursor> = { rows: unknown[]; next: Cursor | null };

export function FastgenticPagedRecordTable<Cursor extends string | number>({
  spec,
  read,
}: {
  spec: z.infer<typeof recordTableSchema>;
  read: (after: Cursor | null, signal: AbortSignal) => Promise<TablePage<Cursor>>;
}) {
  const [cursors, setCursors] = useState<(Cursor | null)[]>([null]);
  const [page, setPage] = useState<TablePage<Cursor>>();
  const [failed, setFailed] = useState(false);
  const [retry, setRetry] = useState(0);
  const [source, setSource] = useState(() => read);
  if (source !== read) {
    setSource(() => read);
    setCursors([null]);
    setPage(undefined);
    setFailed(false);
  }
  const after = cursors.at(-1) ?? null;
  useEffect(() => {
    const controller = new AbortController();
    void read(after, controller.signal).then((result) => {
      if (controller.signal.aborted) return;
      if (!Array.isArray(result.rows) || result.rows.length > 100 ||
          (result.next !== null && (!result.rows.length || result.next === after))) {
        setFailed(true);
        return;
      }
      setPage(result);
    }).catch(() => {
      if (!controller.signal.aborted) setFailed(true);
    });
    return () => controller.abort();
  }, [read, after, retry]);

  function move(next: (Cursor | null)[]) {
    setPage(undefined);
    setFailed(false);
    setCursors(next);
  }

  return (
    <section className="fg-paged-table" aria-label={spec.title} aria-busy={!page && !failed}>
      {failed && <div role="alert">
        {spec.title} page unavailable.
        <button type="button" onClick={() => { setFailed(false); setRetry(value => value + 1); }}>Retry</button>
      </div>}
      {!page && !failed && <p role="status">Loading table page…</p>}
      {page && <FastgenticRecordTable spec={spec} records={page.rows} />}
      <nav aria-label={spec.title + " page controls"}>
        <button type="button" disabled={cursors.length <= 1 || (!page && !failed)}
          onClick={() => move(cursors.slice(0, -1))}>Previous page</button>
        <span aria-live="polite">Page {cursors.length}</span>
        <button type="button" disabled={!page || page.next === null}
          onClick={() => { if (page && page.next !== null) move([...cursors, page.next]); }}>Next page</button>
      </nav>
    </section>
  );
}

export function FastgenticConversationTable({
  client,
  conversation,
  title,
  applicationDigest,
}: {
  client: Pick<FastgenticClient, "conversation">;
  conversation: string;
  title: string;
  applicationDigest: string;
}) {
  const read = useCallback(async (after: string | null, signal: AbortSignal) => {
    const page = await client.conversation(conversation, after, signal);
    if (page.applicationDigest !== applicationDigest) throw new Error("Conversation release changed");
    return { rows: page.turns, next: page.more ? page.cursor : null };
  }, [client, conversation, applicationDigest]);
  return <FastgenticPagedRecordTable read={read} spec={{
    component: "RecordTable@1",
    title,
    key: "execution",
    columns: [
      { field: "execution", label: "Turn", format: "text" },
      { field: "status", label: "Status", format: "text" },
      { field: "revision", label: "Revision", format: "integer" },
    ],
  }} />;
}
