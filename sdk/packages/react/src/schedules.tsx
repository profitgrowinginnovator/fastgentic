import {
  useEffect,
  useRef,
  useState,
  createContext,
  useContext,
  type ReactNode,
} from "react";
import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react";
import {
  FastgenticError,
  type FastgenticClient,
  type ScheduleItem,
  type ScheduleControl,
  type ScheduleStatus,
  type SchedulePage,
} from "@fastgentic/client";
import { FastgenticWorkInbox } from "./work-inbox.js";
type Props = {
  client: Pick<
    FastgenticClient,
    "schedules" | "controlSchedule" | "workScreen"
  >;
  theme?: "system" | "light" | "dark";
  queues?: readonly string[];
  children?: ReactNode;
};
const names = {
  flow: "Flow",
  agentic_worker: "Agentic worker",
  business_event: "Business event",
  human_work: "Human task",
};
const verbs = { pause: "Pause", resume: "Resume", cancel: "Cancel" };
const time = (ms: number | null) =>
  ms === null
    ? "—"
    : new Date(ms).toLocaleString(undefined, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
        timeZone: "UTC",
        hourCycle: "h23",
      });
function frequency({ trigger: t }: ScheduleStatus) {
  return t.type === "once"
    ? "Once"
    : "Every " + (t.interval === 1 ? t.unit : t.interval + " " + t.unit + "s");
}
function latest(s: ScheduleStatus) {
  return s.last_result === "dead"
    ? "Failed"
    : s.last_result === "done"
      ? "Completed"
      : s.last_result === "waiting"
        ? "Waiting"
        : s.last_result
          ? "In progress"
          : "No runs";
}
function useModel({ client, queues, theme, children }: Props) {
  const [data, set] = useState<SchedulePage>(),
    [error, fail] = useState(""),
    [selected, select] = useState<ScheduleItem>(),
    [busy, wait] = useState(false),
    [epoch, change] = useState(0);
  const request = useRef<AbortController | undefined>(undefined);
  function refresh() {
    change((n) => n + 1);
  }
  useEffect(() => {
    const controller = new AbortController();
    request.current = controller;
    wait(false);
    set(undefined);
    fail("");
    select(undefined);
    client
      .schedules(controller.signal)
      .then((page) => {
        if (!controller.signal.aborted) set(page);
      })
      .catch(() => {
        if (!controller.signal.aborted)
          fail(
            "Schedules could not be loaded. Check your connection and access.",
          );
      });
    return () => controller.abort();
  }, [client, epoch]);
  async function control(item: ScheduleItem, c: ScheduleControl) {
    const signal = request.current?.signal;
    if (!signal || signal.aborted || busy || !item.view.controls.includes(c))
      return;
    wait(true);
    try {
      await client.controlSchedule(item.view.status, c, signal);
      if (!signal.aborted) refresh();
    } catch (e) {
      if (!signal.aborted) {
        select(undefined);
        set(undefined);
        fail(
          e instanceof FastgenticError && e.status === 409
            ? "This schedule changed. Reload before deciding."
            : "Change unconfirmed. Reload to check the latest status.",
        );
      }
    } finally {
      if (!signal.aborted) wait(false);
    }
  }
  return {
    data,
    error,
    selected,
    select,
    control,
    busy,
    refresh,
    client,
    queues,
    theme,
    children,
  };
}
const Context = createContext<ReturnType<typeof useModel> | null>(null);
function useBoard() {
  return useContext(Context)!;
}
function Summary() {
  const { data } = useBoard(),
    [days, period] = useState(7);
  if (!data) return null;
  const bars = Array.from({ length: days }, (_, i) => {
    const day = Math.floor(data.as_of / 86400000) - days + i + 1;
    let count = 0,
      done = 0,
      failed = 0;
    for (const item of data.items)
      for (const [d, n, k, f] of item.view.daily)
        if (day === d) {
          count += n;
          done += k;
          failed += f;
        }
    return { day, count, done, failed };
  });
  const max = Math.max(1, ...bars.map((x) => x.count)),
    total = (field: "count" | "done" | "failed") =>
      bars.reduce((sum, x) => sum + x[field], 0);
  return (
    <section className="sc-panel">
      <div className="sc-line">
        <b>Run activity</b>
        <select
          aria-label="Activity period"
          value={days}
          onChange={(e) => period(Number(e.target.value))}
        >
          <option value={7}>Last 7 days</option>
          <option value={14}>Last 14 days</option>
        </select>
      </div>
      <div className="sc-totals">
        <strong>{total("count")}</strong> total runs{" "}
        <b>{total("done")} completed</b>
        <span>{total("count") - total("done") - total("failed")} waiting</span>
        <b>{total("failed")} failed</b>
      </div>
      <div className="sc-bars">
        {bars.map(({ day, count, failed, done }) => {
          const date = new Date(day * 86400000).toLocaleDateString(undefined, {
            month: "short",
            day: "numeric",
            timeZone: "UTC",
          });
          return (
            <div
              key={day}
              role="img"
              aria-label={
                date +
                " UTC, " +
                count +
                " runs, " +
                done +
                " completed, " +
                failed +
                " failed, " +
                (count - done - failed) +
                " waiting"
              }
            >
              <span style={{ height: (100 * count) / max + "%" }}>
                <b>{count}</b>
                <i style={{ height: (100 * failed) / (count || 1) + "%" }} />
                <i
                  className="sc-waiting"
                  style={{
                    height:
                      (100 * (count - failed - done)) / (count || 1) + "%",
                  }}
                />
              </span>
              <small>{date}</small>
            </div>
          );
        })}
      </div>
    </section>
  );
}
function Records() {
  const { data, queues, client, select, theme } = useBoard();
  const [page, go] = useState("Schedules"),
    [query, search] = useState(""),
    [filter, choose] = useState("All statuses");
  if (!data) return null;
  const results = data.items.filter(
    ({ label, view: { status: s } }) =>
      label.toLowerCase().includes(query.trim().toLowerCase()) &&
      (filter === "All statuses" ||
        filter.toLowerCase() === s.state ||
        filter === latest(s)),
  );
  const history = data.items
    .flatMap((item) =>
      item.view.history.map((h) => ({ ...h, label: item.label })),
    )
    .sort((a, b) => b.at - a.at)
    .slice(0, 40);
  return (
    <>
      <nav aria-label="Workspace views" className="sc-tabs">
        {["Schedules", ...(queues?.length ? ["Reviews"] : []), "History"].map(
          (tab) => (
            <button
              key={tab}
              type="button"
              aria-pressed={tab === page}
              onClick={() => go(tab)}
            >
              {tab}
            </button>
          ),
        )}
      </nav>
      {page === "Reviews" && queues ? (
        <FastgenticWorkInbox client={client} queues={queues} theme={theme} />
      ) : page === "History" ? (
        <section className="sc-panel">
          {history.length === 0 && "No recent activity."}
          {history.map((h, i) => (
            <details key={i}>
              <summary>
                {time(h.at)} UTC · {h.label} · {h.operation}
              </summary>
              Receipt <code>{h.receipt}</code>
            </details>
          ))}
        </section>
      ) : (
        <>
          <div className="sc-line">
            <input
              type="search"
              aria-label="Find a schedule"
              placeholder="Find a schedule"
              value={query}
              onChange={(e) => search(e.target.value)}
            />
            <select
              aria-label="Filter schedules"
              value={filter}
              onChange={(e) => choose(e.target.value)}
            >
              {[
                "All statuses",
                "Active",
                "Paused",
                "Failed",
                "Waiting",
                "Finished",
                "Cancelled",
              ].map((x) => (
                <option key={x}>{x}</option>
              ))}
            </select>
          </div>
          <div className="sc-table">
            <div className="sc-row sc-head">
              <span>Schedule</span>
              <span>Frequency</span>
              <span>Next run · UTC</span>
              <span>Last run</span>
            </div>
            {!results.length && (
              <p role="status">
                {data.items.length
                  ? "No matching schedules."
                  : "No schedules available to you."}
              </p>
            )}
            {results.map((item) => {
              const s = item.view.status;
              return (
                <button
                  type="button"
                  key={s.id}
                  className="sc-row"
                  onClick={() => select(item)}
                >
                  <span>
                    <strong>{item.label}</strong>
                    <small>{names[s.target]}</small>
                  </span>
                  <span>{frequency(s)}</span>
                  <span>
                    {s.state === "active" ? time(s.next_ms) : s.state}
                  </span>
                  <b data-result={s.last_result}>{latest(s)}</b>
                  <span aria-hidden="true">›</span>
                </button>
              );
            })}
          </div>
        </>
      )}
    </>
  );
}
function Details({ item }: { item: ScheduleItem }) {
  const { select, control, busy } = useBoard(),
    { status: s, controls } = item.view,
    dialog = useRef<HTMLDialogElement>(null);
  const [confirm, ask] = useState(false);
  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      aria-label={item.label}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) select(undefined);
      }}
    >
      <div className="sc-line">
        <small>{names[s.target]}</small>
        <button type="button" disabled={busy} onClick={() => select(undefined)}>
          Close
        </button>
      </div>
      <h2>{item.label}</h2>
      <dl>
        {Object.entries({
          Status: s.state,
          Frequency: frequency(s),
          "Next run (UTC)": s.state === "active" ? time(s.next_ms) : "—",
          "Time zone":
            s.trigger.type === "once" ? "Explicit offset" : s.trigger.zone,
          "Last scheduled (UTC)": time(s.last_ms),
          Result: latest(s),
        }).map(([k, v]) => (
          <div key={k} className="sc-line">
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
      {s.error && (
        <p role="alert">
          {s.error === "worker_rejected"
            ? "The worker declined this request. Check the worker’s grants and model configuration."
            : s.error === "unavailable"
              ? "Delivery is unconfirmed. Check the receipt before retrying."
              : "Execution failed. Inspect the receipt for details."}
        </p>
      )}
      {s.target === "human_work" && (
        <p>
          This timer can create a request. Only an eligible reviewer can decide.
        </p>
      )}
      <details>
        <summary>Run details</summary>Release <code>{s.digest}</code>Revision{" "}
        {s.revision}
        {s.receipt && (
          <>
            {" "}
            · Receipt <code>{s.receipt}</code>
          </>
        )}
      </details>
      {confirm && (
        <p>
          Cancel future runs? Work already dispatched will continue. Resuming
          requires a new signed revision.
        </p>
      )}
      <div className="sc-actions">
        {controls
          .filter((c) => !confirm || c === "cancel")
          .map((c) => (
            <button
              type="button"
              disabled={busy}
              key={c}
              onClick={() =>
                c === "cancel" && !confirm ? ask(true) : void control(item, c)
              }
            >
              {confirm ? "Confirm cancellation" : verbs[c] + " schedule"}
            </button>
          ))}
      </div>
    </dialog>
  );
}
function Board({ children }: ComponentRenderProps) {
  const {
    data,
    error,
    selected,
    select,
    busy,
    refresh,
    children: chat,
  } = useBoard();
  return (
    <div className="sc-layout">
      <div>
        <div className="sc-line">
          <h2>Schedules</h2>
          <button type="button" disabled={busy} onClick={refresh}>
            Refresh
          </button>
        </div>
        {error ? (
          <p role="alert">{error}</p>
        ) : !data ? (
          <p role="status">Loading schedules…</p>
        ) : (
          children
        )}
        {selected && <Details item={selected} />}
      </div>
      {chat && (
        <div className="sc-chat">
          <h3>Workspace assistant</h3>
          {data?.items
            .filter((x) => x.view.status.last_result === "dead")
            .map((x) => (
              <button
                type="button"
                key={x.view.status.id}
                onClick={() => select(x)}
              >
                {x.label} · Inspect failed run →
              </button>
            ))}
          {chat}
        </div>
      )}
    </div>
  );
}
const registry = {
  ScheduleBoard: Board,
  RunActivity: Summary,
  ScheduleRecords: Records,
};
export function FastgenticSchedules(props: Props) {
  const state = useModel(props);
  const spec = {
    root: "board",
    elements: {
      board: {
        type: "ScheduleBoard",
        props: {},
        children: state.data?.layout ?? [],
      },
      chart: { type: "RunActivity", props: {}, children: [] },
      records: { type: "ScheduleRecords", props: {}, children: [] },
    },
  };
  return (
    <div className="fg-webchat fg-schedules" data-theme={props.theme}>
      <Context.Provider value={state}>
        <JSONUIProvider registry={registry}>
          <Renderer spec={spec} registry={registry} />
        </JSONUIProvider>
      </Context.Provider>
    </div>
  );
}
