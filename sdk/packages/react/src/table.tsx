import { createContext, useContext, Fragment, type ReactNode, useCallback, useEffect, useState } from "react";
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
export type RecordBadge = {
  column: number;
  progress?: string;
  value: string;
  tone: "success" | "warning" | "danger" | "neutral";
};
export type RecordRowNavigation = ReadonlyMap<string, { label: string; open: () => void; actions?: ReactNode; badge?: RecordBadge }>;
export type RecordPage = { limit: number; page: number };
export const RecordPagingContext = createContext<{
  initialSize?: number;
  positions?: Map<string, RecordPage>;
}>({});

type Grid = {
  title: string;
  headers: string[];
  rows: { id: string; cells: string[] }[];
};
export const recordTableRegistry = {
  RecordTable: ({ element, navigation }: ComponentRenderProps<Grid> & { navigation?: RecordRowNavigation }) => {
    const { rows, headers, title } = element.props;
    const { initialSize = 10, positions } = useContext(RecordPagingContext);
    const tableKey = JSON.stringify([title, rows.map(row => row.id)]);
    const [{limit, page}, setPosition] = useState<RecordPage>(() =>
      positions?.get(tableKey) ?? { limit: initialSize, page: 0 }
    );
    const [expanded, expand] = useState<string>();
    const navigable = rows.some(row => navigation?.has(row.id));
    const inline = rows.some(row => navigation?.get(row.id)?.actions);
    const pages = Math.ceil(rows.length / limit);
    const current = Math.min(page, Math.max(0, pages - 1));
    const first = Math.max(0, Math.min(current - 1, pages - 3));
    const sizes = [...new Set([2, 5, 10, 25, 50, initialSize, limit, rows.length])]
      .filter(n => n <= rows.length).sort((a, b) => a - b);
    function move(page: number, size = limit) {
      const next = { page, limit: size };
      expand(undefined);
      setPosition(next);
      if (!positions) return;
      positions.set(tableKey, next);
      if (positions.size > 16) positions.delete(positions.keys().next().value!);
    }
    const start = current * limit;
    const visible = navigable ? rows.slice(start, start + limit) : rows;
    return (
    <div className="record-table" role="region" tabIndex={0} aria-label={element.props.title}>
      <table data-navigable={navigable || undefined}>
        <caption>{element.props.title}</caption>
        <thead>
          <tr>
            {element.props.headers.map((h, i) => (
              <th scope="col" key={i}>
                {h}
              </th>
            ))}
            {inline && <th scope="col">Actions</th>}
          </tr>
        </thead>
        <tbody>
          {visible.map((row) => {
            const target = navigation?.get(row.id);
            return (
              <Fragment key={row.id}>
              <tr data-openable={target ? true : undefined}>
                {row.cells.map((value, i) => (
                  <td key={i} data-column={element.props.headers[i]}>
                    {target && i === 0 ? (
                      <button type="button" className="fg-open-record"
                        aria-label={`Open ${value || row.id} · ${target.label}`}
                        onClick={target.open}>{value || row.id}</button>
                    ) : target?.badge?.column === i && target.badge.value === value ? (
                      <span className="fg-badge" data-tone={target.badge.progress ? "neutral" : target.badge.tone}>{target.badge.progress ?? value}</span>
                    ) : value}
                  </td>
                ))}
                {inline && <td className="fg-row-menu">
                  {target?.actions && <button type="button"
                    aria-label={`Actions for ${target.label}`}
                    aria-expanded={expanded === row.id}
                    onClick={() => expand(expanded === row.id ? undefined : row.id)}>
                    {expanded === row.id ? "Close" : "Actions"}<svg aria-hidden="true" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.7"><path d="m4 6 4 4 4-4"/></svg>
                  </button>}
                </td>}
              </tr>
              {expanded === row.id && target?.actions && (
                <tr className="fg-row-options">
                  <td colSpan={headers.length + 1}>
                    <div className="fg-action-panel" role="group" aria-label={target.label + " actions"}>
                      {target.actions}
                    </div>
                  </td>
                </tr>
              )}
              </Fragment>
            );
          })}
        </tbody>
      </table>
      {navigable && rows.length > 2 && (
        <nav aria-label={title + " pages"} className="fg-table-pages">
          <span aria-live="polite" aria-atomic="true">
            <strong>{start + 1}–{start + visible.length}</strong> of {rows.length}
          </span>
          <label>Rows per page
            <select value={Math.min(limit, rows.length)} onChange={e => move(0, Number(e.target.value))}>
              {sizes.map(size => <option key={size} value={size}>{size}</option>)}
            </select>
          </label>
          {pages > 1 && (
            <div className="fg-page-buttons">
              <button type="button" aria-label="Previous" disabled={!current} onClick={() => move(current - 1)}>
                <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.7"><path d="m10 3-5 5 5 5"/></svg>
              </button>
              {Array.from({ length: Math.min(3, pages) }, (_, i) => first + i).map(n => (
                <button type="button" key={n} aria-label={`Page ${n + 1}`}
                  aria-current={n === current ? "page" : undefined}
                  onClick={() => { if (n !== current) move(n); }}>{n + 1}</button>
              ))}
              <button type="button" aria-label="Next" disabled={current + 1 === pages} onClick={() => move(current + 1)}>
                <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.7"><path d="m6 3 5 5-5 5"/></svg>
              </button>
            </div>
          )}
        </nav>
      )}
    </div>
  )},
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
