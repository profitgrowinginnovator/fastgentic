import {
  useState as state,
  useContext,
  createContext,
  useEffect,
  useRef,
} from "react";
import { JSONUIProvider, Renderer } from "@json-render/react";
import { FastgenticAuditTimeline } from "./audit.js";
const paths: Record<string, string> = {
  moon: "M21 14a9 9 0 0 1-11-11A9 9 0 1 0 21 14Z",
  sun: "M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2",
  down: "M6 9l6 6 6-6",
  next: "M9 6l6 6-6 6",
  prev: "M15 6l-6 6 6 6",
  close: "M6 6l12 12M18 6 6 18",
  search: "M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 1 1 13 0M16 16l5 5",
  alert: "M12 8v5m0 3v.1M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0",
  cloud: "M3 3l18 18M6 7a6 6 0 0 0 1 11h8M10 5a6 6 0 0 1 8 5 4 4 0 0 1 3 6",
  file: "M5 2h10l4 4v16H5zM14 2v5h5M9 12h6m-6 4h4",
  house: "M3 11l9-8 9 8v10h-6v-7H9v7H3z",
  plane:
    "M3 13l7-3V5a2 2 0 0 1 4 0v5l7 3v3l-7-2v4l2 2v1l-4-1-4 1v-1l2-2v-4l-7 2z",
  user: "M14 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M3 21v-2a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v2m2-14v6m-3-3h6",
  download: "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5",
  check: "M5 12l5 5L20 6",
  pulse: "M2 12h5l3-8 4 16 3-8h5",
  filter: "M3 6h9m4 0h5M3 17h4m4 0h10M12 3v6m-5 5v6",
  copy: "M8 8h12v13H8zM4 16H3V3h12v1",
  box: "M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5M12 12v10",
};
function I({ n }: { n: string }) {
  return (
    <svg
      width="18"
      height="18"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={paths[n]} />
    </svg>
  );
}
import { z } from "zod";
import type { ComponentRenderProps } from "@json-render/react";
const hash = z.string().regex(/^[a-f0-9]{64}$/),
  num = z.number().int().nonnegative(),
  word = z.string().regex(/^[a-z_-]{1,64}$/);
const stamp = num.max(8640000000000000);
const snapshot = z.object({
  schema: z.literal(1),
  as_of: stamp,
  more: z.boolean(),
  export: z.boolean(),
  records: z
    .array(
      z.object({
        id: hash,
        started: stamp,
        updated: stamp,
        trace: hash,
        pin: hash,
        status: word,
        decision: word,
        attempt: num,
        count: num,
        actor: hash,
        head: hash,
      }),
    )
    .max(32),
});
const pageSchema = z.object({
  schema: z.literal(1),
  cursor: hash,
  more: z.boolean(),
  events: z
    .array(
      z.object({
        entry: z
          .object({
            schema: z.literal(1),
            policy: hash,
            before: hash.nullable(),
            after: hash,
            subject: hash,
            origin: hash.nullable(),
            target: hash,
            attempt: num,
            revision: num,
            seq: num,
            at: stamp,
            actor: hash,
            execution: hash,
            trace: hash,
            status: word,
            decision: word,
            previous: hash.nullable(),
            pin: hash,
          })
          .strict(),
        checksum: hash,
      }),
    )
    .min(1)
    .max(16),
});
type Snapshot = z.infer<typeof snapshot>;
type Props = {
  source: string;
  back: () => void;
  read: (
    operation: "operations" | "audit" | "audit-export",
    execution: string | undefined,
    after: string | null,
    signal: AbortSignal,
  ) => Promise<unknown>;
};
const short = (id: string) => id.slice(0, 12),
  clock = (t: number) => new Date(t).toISOString().slice(11, 19);
const title = (v: string) =>
  v.charAt(0).toUpperCase() + v.slice(1).replaceAll(/[-_]/g, " ");
const runs = (v: Snapshot) =>
  v.records.map((r) => ({
    ...r,
    age: Math.max(0, (v.as_of - r.started) / 1000),
    ms: Math.max(0, r.updated - r.started),
    status: title(r.status),
    ref: short(r.id),
  }));
type Run = ReturnType<typeof runs>[number];
const fmt = (r: { ms: number }) =>
  r.ms < 1000 ? r.ms + " ms" : (r.ms / 1000).toFixed(1) + " s";
export function FastgenticOperations(props: Props) {
  const [value, set] = state<Snapshot>(),
    [error, fail] = state(false),
    [revision, refresh] = state(0);
  useEffect(() => {
    const c = new AbortController();
    fail(false);
    set(undefined);
    props
      .read("operations", undefined, null, c.signal)
      .then((v) => snapshot.parse(v))
      .then((v) => {
        if (!c.signal.aborted) set(v);
      })
      .catch(() => {
        if (!c.signal.aborted) fail(true);
      });
    return () => c.abort();
  }, [revision, props.source, props.read]);
  const reload = () => refresh((n) => n + 1);
  return (
    <div className="fg-operations">
      {value ? (
        <Overview {...props} value={value} reload={reload} />
      ) : (
        <div className="shell">
          <main className="wrap">
            <h1>Operations</h1>
            <p role={error ? "alert" : "status"}>
              {error
                ? "Cannot read this snapshot. Check access and source availability."
                : "Reading the signed history provider…"}
            </p>
            {error && <button onClick={reload}>Retry</button>}{" "}
            <button onClick={props.back}>Back to Explorer</button>
          </main>
        </div>
      )}
    </div>
  );
}
function useModel({
  value,
  source,
  back,
  read,
  reload,
}: Props & { value: Snapshot; reload: () => void }) {
  const [dark, D] = state(false),
    [view, V] = state("Overview"),
    [range, R] = state("Last hour"),
    [q, Q] = state(""),
    [status, S] = state("All statuses"),
    [page, P] = state(0),
    [open, O] = state<Run | null>(null),
    [metric, M] = state(0);
  const mins = {
      "Last hour": 60,
      "Last 30 minutes": 30,
      "Last 15 minutes": 15,
    }[range]!,
    data = runs(value).filter((r) => r.age < mins * 60);
  const go = (v: string, s = "All statuses") => {
    V(v);
    P(0);
    S(s);
    Q("");
    window.scrollTo(0, 0);
  };

  return {
    value,
    source,
    back,
    read,
    reload,
    view,
    go,
    dark,
    D,
    range,
    R,
    mins,
    data,
    q,
    Q,
    status,
    S,
    page,
    P,
    open,
    O,
    metric,
    M,
  };
}
const C = createContext<ReturnType<typeof useModel> | null>(null),
  use = () => useContext(C)!;
const spec = {
  root: "workspace",
  elements: {
    workspace: {
      type: "Workspace",
      props: {
        views: ["Overview", "Executions", "Audit trail", "Runtime"],
      },
      children: ["summary", "records"],
    },
    summary: {
      type: "Summary",
      props: {
        metrics: ["Executions", "Success rate", "P95 elapsed", "Waiting"],
        title: "Needs attention",
      },
      children: [],
    },
    records: { type: "Records", props: { pageSize: 7 }, children: [] },
  },
};

function Overview(props: Parameters<typeof useModel>[0]) {
  const model = useModel(props);
  return (
    <C.Provider value={model}>
      <JSONUIProvider registry={registry}>
        <Renderer registry={registry} spec={spec} />
      </JSONUIProvider>
    </C.Provider>
  );
}
function Select({
  label,
  options,
  value,
  change,
  icon,
}: {
  label: string;
  options: string[];
  value: string;
  change: (v: string) => void;
  icon: string;
}) {
  return (
    <label className="select">
      {icon && <I n={icon} />}
      <select
        aria-label={label}
        value={value}
        onChange={(e) => change(e.target.value)}
      >
        {options.map((o) => (
          <option key={o}>{o}</option>
        ))}
      </select>
      <I n="down" />
    </label>
  );
}
function Workspace({ element, children }: ComponentRenderProps) {
  let { value, source, back, reload, view, go, dark, D, range, R, P, open, O } =
    use();
  return (
    <div className={dark ? "shell night" : "shell"}>
      <header>
        <div className="wrap bar">
          <div className="logo">
            <svg width="32" height="32" viewBox="0 0 32 32" aria-hidden="true">
              <path
                fill="currentColor"
                d="M8 3h23l-5 7H3zM3 13h20l-5 7H3zM3 23h11l-5 7H3z"
              />
            </svg>
            Fastgentic
          </div>
          <nav>
            {(element.props.views as string[]).map((v) => (
              <button
                key={v}
                aria-current={view === v ? "page" : undefined}
                onClick={() => go(v)}
              >
                {v}
              </button>
            ))}
          </nav>
          <span className="grow" />
          <button onClick={back}>Explorer</button>
          <button
            className="square"
            aria-label={dark ? "Light mode" : "Dark mode"}
            onClick={() => D(!dark)}
          >
            <I n={dark ? "sun" : "moon"} />
          </button>
          <span className="avatar" title={source}>
            {source[0]}
          </span>
        </div>
      </header>
      <main className="wrap">
        <div className="heading">
          <div>
            <div className="over">
              {source} <span>/</span> Operations
            </div>
            <h1>{view === "Overview" ? "Operations overview" : view}</h1>
          </div>
          <div className="tools">
            <small>{clock(value.as_of)} UTC</small>
            <button onClick={reload}>Refresh</button>
            <Select
              label="Time range"
              value={range}
              options={["Last 15 minutes", "Last 30 minutes", "Last hour"]}
              change={(v) => {
                R(v);
                P(0);
              }}
              icon="clock"
            />
          </div>
        </div>
        {children}
        <footer>
          {value.more ? "Latest 32 starts only" : "Recorded starts"} · As of{" "}
          {new Date(value.as_of).toISOString().slice(0, 10)} · All times UTC
        </footer>
      </main>
      {open && <Detail r={open} close={() => O(null)} />}
    </div>
  );
}
const terminal = (r: Run) =>
  ["Completed", "Failed", "Cancelled"].includes(r.status);
const success = (d: Run[]) => {
  let done = d.filter(terminal);
  return done.length
    ? Math.round(
        (1000 * done.filter((r) => r.status === "Completed").length) /
          done.length,
      ) / 10
    : 0;
};
const calc: ((d: Run[]) => number)[] = [
  (d) => d.length,
  success,
  (d) =>
    d
      .filter(terminal)
      .map((r) => r.ms)
      .sort((a, b) => a - b)[Math.ceil(0.95 * d.filter(terminal).length) - 1] ||
    0,
  (d) => d.filter((r) => r.status === "Waiting").length,
];
function Chart() {
  const { value, metric: m, mins, data } = use(),
    [hover, H] = state<number | null>(null);
  let count = mins === 60 ? 24 : 12,
    step = (mins * 60) / count,
    values = Array.from({ length: count }, (_, j) =>
      calc[m](data.filter((r) => count - 1 - Math.floor(r.age / step) === j)),
    ),
    max = m === 1 ? 100 : Math.ceil(Math.max(1, ...values) / 4) * 4,
    unit = ["", "%", " ms", ""][m];
  const pts = values.map((v, j) => [
    (j * 720) / (count - 1),
    148 - (v * 144) / max,
  ]);
  let path = "M" + pts[0];
  for (let j = 1; j < count; j++) {
    let [x, y] = pts[j - 1],
      [a, b] = pts[j];
    path += " C" + [x + 12, y, a - 12, b, a, b];
  }
  const label = (j: number) =>
    clock(value.as_of - (count - j) * step * 1000).slice(0, step % 60 ? 8 : 5);
  return (
    <div
      className="plot"
      role="img"
      aria-label={values.map((v, j) => label(j) + " " + v + unit).join(", ")}
      onPointerLeave={() => H(null)}
      onPointerMove={(e) => {
        let b = e.currentTarget.getBoundingClientRect();
        H(
          Math.max(
            0,
            Math.min(
              count - 1,
              Math.round(((e.clientX - b.left) * (count - 1)) / b.width),
            ),
          ),
        );
      }}
    >
      {[0, 1, 2, 3, 4].map((i) => (
        <div
          className="gridline"
          key={i}
          style={{ top: ((4 + 36 * i) / 148) * 100 + "%" }}
        >
          <span>{(max * (4 - i)) / 4}</span>
        </div>
      ))}
      <svg viewBox="0 0 720 148" preserveAspectRatio="none">
        <defs>
          <linearGradient id="wash" x2="0" y2="1">
            <stop stopColor="currentColor" stopOpacity=".23" />
            <stop offset="1" stopColor="currentColor" stopOpacity=".01" />
          </linearGradient>
        </defs>
        <path d={path + " L720 148H0Z"} fill="url(#wash)" />
        <path
          d={path}
          stroke="currentColor"
          fill="none"
          strokeWidth="2.6"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      {[0, 1, 2, 3, 4].map((i) => (
        <span key={i} className="tick" style={{ left: i * 25 + "%" }}>
          {clock(value.as_of - (1 - i / 4) * mins * 60000).slice(0, 5)}
        </span>
      ))}
      {hover !== null && pts[hover] && (
        <span
          className="tip"
          style={{
            left: Math.min(85, Math.max(15, (hover / (count - 1)) * 100)) + "%",
          }}
        >
          {label(hover)} · {values[hover]}
          {unit}
        </span>
      )}
    </div>
  );
}
function Summary({ element }: ComponentRenderProps) {
  const { view, metric, M, data, go, O, mins } = use();
  if (view === "Runtime") return <Runtime />;
  if (view !== "Overview") return null;
  const failed = data.filter((r) => r.status === "Failed"),
    wait = data.filter((r) => r.status === "Waiting");
  return (
    <div className="panels">
      <section className="chart">
        <div className="metrics">
          {(element.props.metrics as string[]).map((name, i) => (
            <button key={name} aria-pressed={i === metric} onClick={() => M(i)}>
              <span>{name}</span>
              <b>
                {(i === 1 || i === 2) && !data.some(terminal)
                  ? "—"
                  : i === 2
                    ? fmt({ ms: calc[i](data) })
                    : String(calc[i](data)) + (i === 1 ? "%" : "")}
              </b>
            </button>
          ))}
        </div>
        <Chart key={metric} />
        <div className="legend">
          <i />
          {
            [
              "Workflow starts",
              "Success rate excluding pending runs (%)",
              "P95 terminal elapsed (ms)",
              "Waiting executions",
            ][metric]
          }{" "}
          · {mins === 15 ? "75-second intervals" : "2½-minute intervals"}
        </div>
      </section>
      <section className="alerts">
        <h2>
          {String(element.props.title)}

          <em>{failed.length + wait.length}</em>
        </h2>
        {(
          [
            ["alert", "red", "Failed", "Review the last recorded step", failed],
            ["clock", "gold", "Waiting", "Inspect outstanding work", wait],
          ] as const
        ).map(([icon, color, label, sub, items]) => (
          <button key={label} onClick={() => go("Executions", label)}>
            <span className={"icon " + color}>
              <I n={icon} />
            </span>
            <span>
              <strong>
                {items.length} {label.toLowerCase()} executions
              </strong>
              <small>{sub}</small>
            </span>
            <I n="next" />
          </button>
        ))}
        <button onClick={() => go("Runtime")}>
          <span className="icon purple">
            <I n="cloud" />
          </span>
          <span>
            <strong>Runtime summary</strong>
            <small>Attempts and pinned releases</small>
          </span>
          <I n="next" />
        </button>
      </section>
    </div>
  );
}
function Badge({ s }: { s: string }) {
  return (
    <span
      className={
        "badge " +
        ((
          {
            Failed: "red",
            Completed: "green",
            Waiting: "gold",
            Denied: "red",
          } as Record<string, string>
        )[s] ?? "purple")
      }
    >
      <i />
      {s}
    </span>
  );
}
function Records({ element }: ComponentRenderProps) {
  const { view, data, q, Q, status, S, page, P, O, go } = use();
  if (view === "Runtime") return null;
  let audit = view === "Audit trail",
    overview = view === "Overview",
    size = Number(element.props.pageSize);
  const results = data.filter(
    (r) =>
      (status === "All statuses" || r.status === status) &&
      [r.pin, r.id, r.ref, r.trace, r.actor, r.decision]
        .join(" ")
        .toLowerCase()
        .includes(q.trim().toLowerCase()),
  );
  return (
    <section className="records">
      <div className="filters">
        <h2>
          {overview
            ? "Recent executions"
            : audit
              ? "Audit by execution"
              : "All executions"}
          <em>{results.length}</em>
        </h2>
        <div className="tools">
          <label className="search">
            <I n="search" />
            <input
              type="search"
              aria-label="Search executions"
              placeholder={
                audit ? "Search actor or trace" : "Search release or trace"
              }
              value={q}
              onChange={(e) => {
                Q(e.target.value);
                P(0);
              }}
            />
          </label>
          <Select
            label="Status"
            icon="filter"
            value={status}
            change={(x) => {
              S(x);
              P(0);
            }}
            options={[
              "All statuses",
              "Completed",
              "Waiting",
              "Failed",
              ...new Set(
                data
                  .map((r) => r.status)
                  .filter(
                    (s) => !["Completed", "Waiting", "Failed"].includes(s),
                  ),
              ),
            ]}
          />
        </div>
      </div>
      <div className="row columns">
        <span>Execution</span>
        <span>Status</span>
        <span>{audit ? "Last actor" : "Latest step"}</span>
        <span>Trace ID</span>
        <span>{audit ? "Events" : "Elapsed"}</span>
        <span>Started ↓</span>
      </div>
      {results.slice(page * size, (page + 1) * size).map((r) => (
        <button className="row item" key={r.id} onClick={() => O(r)}>
          <span className="name">
            <span className="icon app0">
              <I n="file" />
            </span>
            <span>
              <strong>{r.ref}</strong>
              <small>Pin · {short(r.pin)}</small>
            </span>
          </span>
          <Badge s={r.status} />
          <span>{audit ? short(r.actor) : title(r.decision)}</span>
          <code>{short(r.trace)}</code>
          <span>{audit ? r.count : fmt(r)}</span>
          <span>{clock(r.started)}</span>
          <I n="next" />
        </button>
      ))}
      {!results.length ? (
        <div className="empty">
          No matching executions{" "}
          <button onClick={() => go(view)}>Reset filters</button>
        </div>
      ) : (
        <div className="pages">
          <small>
            {page * size + 1}–{Math.min(results.length, (page + 1) * size)} of{" "}
            {results.length}
          </small>
          <button
            disabled={!page}
            onClick={() => P(page - 1)}
            aria-label="Previous page"
          >
            <I n="prev" />
          </button>
          <button
            disabled={(page + 1) * size >= results.length}
            onClick={() => P(page + 1)}
            aria-label="Next page"
          >
            <I n="next" />
          </button>
        </div>
      )}
    </section>
  );
}

function Runtime() {
  const { data, value } = use();
  return (
    <section className="records">
      <div className="filters">
        <h2>Runtime summary</h2>
        <small>
          Selected starts · {value.more ? "Limited to 32" : "All available"}
        </small>
      </div>
      <div className="metrics">
        {[
          ["Pinned releases", new Set(data.map((r) => r.pin)).size],
          ["Correlated traces", new Set(data.map((r) => r.trace)).size],
          ["Attempts", data.reduce((a, r) => a + r.attempt, 0)],
          ["Audit events", data.reduce((a, r) => a + r.count, 0)],
        ].map(([k, n]) => (
          <div key={k}>
            <span>{k}</span>
            <b>{n}</b>
          </div>
        ))}
      </div>
    </section>
  );
}
function Detail({ r, close }: { r: Run; close: () => void }) {
  const { view, read, value } = use(),
    [tab, T] = state(view === "Audit trail" ? "Audit trail" : "Trace"),
    ref = useRef<HTMLDialogElement>(null);
  const [entries, set] = state<z.infer<typeof pageSchema>["events"]>([]),
    [busy, loading] = state(true),
    [error, fail] = state(false);
  const request = useRef<AbortController | null>(null);
  async function load(download = false) {
    const c = new AbortController();
    request.current = c;
    loading(true);
    fail(false);
    try {
      let cursor: string | null = null;
      const records: typeof entries = [];
      for (let i = 0; i < 16; i++) {
        const page = pageSchema.parse(
          await read(
            download ? "audit-export" : "audit",
            r.id,
            cursor,
            c.signal,
          ),
        );
        if (c.signal.aborted) return;
        for (const item of page.events) {
          const e = item.entry;
          if (
            e.execution !== r.id ||
            e.trace !== r.trace ||
            e.seq !== records.length + 1 ||
            e.previous !== cursor ||
            e.pin !== r.pin
          )
            throw Error();
          records.push(item);
          cursor = item.checksum;
        }
        if (cursor !== page.cursor) throw Error();
        if (!page.more) break;
      }
      if (records.length !== r.count || cursor !== r.head) throw Error();
      if (download) {
        const link = document.createElement("a");
        link.href = URL.createObjectURL(
          new Blob(
            [JSON.stringify({ schema: 1, head: r.head, events: records })],
            { type: "application/json" },
          ),
        );
        link.download = r.ref + "-audit.json";
        link.click();
        setTimeout(() => URL.revokeObjectURL(link.href), 1000);
      } else set(records);
    } catch {
      if (!c.signal.aborted) fail(true);
    } finally {
      if (!c.signal.aborted) loading(false);
    }
  }
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    void load();
    return () => {
      request.current?.abort();
      d.close();
    };
  }, []);
  const rows = entries.map(({ entry: e }) => ({
    revision: e.seq,
    actor: short(e.actor),
    event: title(e.decision),
    time: clock(e.at),
    note: title(e.status),
  }));
  return (
    <dialog
      ref={ref}
      aria-label="Execution details"
      onCancel={close}
      onClick={(e) => {
        if (e.target === ref.current) close();
      }}
    >
      <article>
        <div className="spread">
          <div className="over">Execution details</div>
          <button className="square" onClick={close} aria-label="Close details">
            <I n="close" />
          </button>
        </div>
        <h2>Execution {r.ref}</h2>
        <div className="inline">
          <Badge s={r.status} />
          <code>Trace · {short(r.trace)}</code>
        </div>
        <dl>
          <dt>Started</dt>
          <dd>{clock(r.started)} UTC</dd>
          <dt>Elapsed</dt>
          <dd>{fmt(r)}</dd>
          <dt>Trace ID</dt>
          <dd>{r.trace}</dd>
          <dt>Pinned release</dt>
          <dd>{r.pin}</dd>
        </dl>
        <p role="status">{busy ? "Reading verified pages…" : ""}</p>
        {error && (
          <p role="alert">
            Cannot verify this snapshot. Refresh to check for changes. Exports
            require separate access. The limit is 256 events.
          </p>
        )}
        <nav>
          {["Trace", "Logs", "Audit trail"].map((x) => (
            <button aria-pressed={x === tab} key={x} onClick={() => T(x)}>
              {x}
            </button>
          ))}
        </nav>
        {tab === "Trace" ? (
          <ol className="trace">
            {rows.map((e, i) => (
              <li key={i}>
                <span
                  className={
                    "icon " +
                    (i === rows.length - 1 && r.status !== "Completed"
                      ? r.status === "Waiting"
                        ? "gold"
                        : "red"
                      : "green")
                  }
                >
                  <I
                    n={
                      i === rows.length - 1 && r.status !== "Completed"
                        ? r.status === "Waiting"
                          ? "clock"
                          : "alert"
                        : "check"
                    }
                  />
                </span>
                <div>
                  <strong>{e.event}</strong>
                  <small>{e.actor}</small>
                  <p>{e.note}</p>
                </div>
                <time>{e.time}</time>
              </li>
            ))}
          </ol>
        ) : tab === "Logs" ? (
          <div className="logs">
            <p>Durable event log · Payloads redacted</p>
            {rows.map((e) => (
              <div key={e.revision}>
                <code>
                  {e.time} {short(r.trace)}
                </code>
                <strong>
                  {e.actor} · {e.event}
                </strong>
              </div>
            ))}
          </div>
        ) : (
          <div className="audit">
            {Array.from({ length: Math.ceil(rows.length / 32) }, (_, i) => (
              <FastgenticAuditTimeline
                key={i}
                spec={{
                  component: "AuditTimeline@1",
                  title: "Recorded decisions",
                  empty: "No events",
                  revisionLabel: "Event",
                }}
                items={rows
                  .slice(i * 32, i * 32 + 32)
                  .map(({ revision, event, note, actor, time }) => ({
                    revision,
                    event,
                    note: time + " · " + actor + " · " + note,
                  }))}
              />
            ))}
            {value.export && (
              <button
                disabled={busy || !entries.length}
                className="primary"
                onClick={() => load(true)}
              >
                <I n="download" />
                Download audit
              </button>
            )}
          </div>
        )}
      </article>
    </dialog>
  );
}
const registry = { Workspace, Summary, Records };
