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
      typeof record[key] !== "string" ||
      !record[key] ||
      record[key].length > 160 ||
      ids.has(record[key])
    )
      return <p role="alert">Invalid table row.</p>;
    ids.add(record[key]);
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
    rows.push({ id: record[key], cells });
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
