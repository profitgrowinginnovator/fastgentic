export type ScheduleControl = "pause" | "resume" | "cancel";
export type ScheduleStatus = {
  id: string;
  revision: number;
  generation: number;
  state: "active" | "paused" | "cancelled" | "finished";
  target: "flow" | "human_work" | "agentic_worker" | "business_event";
  reference: string;
  digest: string;
  trigger:
    | { type: "once"; at: string }
    | {
        type: "every";
        unit: string;
        interval: number;
        anchor: string;
        zone: string;
      };
  next_ms: number | null;
  last_ms: number | null;
  last_result: string | null;
  error: string | null;
  receipt: string | null;
};
export type ScheduleItem = {
  label: string;
  view: {
    status: ScheduleStatus;
    controls: ScheduleControl[];
    history: { at: number; operation: string; receipt: string }[];
    daily: [number, number, number, number][];
  };
};
export type SchedulePage = {
  schema: 1;
  layout: ("chart" | "records")[];
  as_of: number;
  items: ScheduleItem[];
};
const obj = (x: unknown): x is Record<string, unknown> =>
  typeof x === "object" && x !== null && !Array.isArray(x);
const safe = (n: unknown): n is number =>
  typeof n === "number" && Number.isSafeInteger(n) && n >= 0;
const stamp = (n: unknown) => safe(n) && n <= 253402300799999;
const str = (s: unknown): s is string =>
  typeof s === "string" &&
  s.length > 0 &&
  s.length <= 128 &&
  !/[\u0000-\u001f]/.test(s);
const digest = (v: unknown) => str(v) && /^[a-f0-9]{64}$/.test(v);
export const idValid = (v: unknown) => str(v) && /^[a-zA-Z0-9._@-]+$/.test(v);
export function validControl(
  id: unknown,
  revision: unknown,
  generation: unknown,
  control: unknown,
) {
  return (
    idValid(id) &&
    safe(revision) &&
    revision > 0 &&
    safe(generation) &&
    generation > 0 &&
    str(control) &&
    ["pause", "resume", "cancel"].includes(control)
  );
}
export function schedulePage(x: unknown): x is SchedulePage {
  const ids = new Set<string>();
  return (
    obj(x) &&
    x.schema === 1 &&
    Array.isArray(x.layout) &&
    x.layout.length <= 2 &&
    x.layout.every((v) => v === "chart" || v === "records") &&
    ["records", "chart,records", "records,chart"].includes(
      x.layout.join(","),
    ) &&
    stamp(x.as_of) &&
    Array.isArray(x.items) &&
    x.items.length <= 32 &&
    x.items.every((item: unknown) => {
      if (
        !obj(item) ||
        !str(item.label) ||
        !obj(item.view) ||
        !obj(item.view.status)
      )
        return false;
      const { controls, history, daily, status: s } = item.view,
        t = s.trigger;
      if (!str(s.id) || ids.has(s.id)) return false;
      ids.add(s.id);
      return (
        validControl(s.id, s.revision, s.generation, "pause") &&
        idValid(s.reference) &&
        digest(s.digest) &&
        str(s.state) &&
        ["active", "paused", "cancelled", "finished"].includes(s.state) &&
        str(s.target) &&
        ["flow", "agentic_worker", "human_work", "business_event"].includes(
          s.target,
        ) &&
        [s.next_ms, s.last_ms].every((v) => v === null || stamp(v)) &&
        (s.receipt === null || digest(s.receipt)) &&
        (s.error === null || str(s.error)) &&
        (s.last_result === null ||
          (str(s.last_result) &&
            [
              "outbox",
              "sent",
              "ready",
              "leased",
              "waiting",
              "done",
              "dead",
            ].includes(s.last_result))) &&
        obj(t) &&
        (t.type === "once"
          ? str(t.at) && Number.isFinite(Date.parse(t.at))
          : t.type === "every" &&
            str(t.unit) &&
            ["minute", "hour", "day", "week", "month", "year"].includes(
              t.unit,
            ) &&
            safe(t.interval) &&
            t.interval >= 1 &&
            t.interval <= 10000 &&
            str(t.zone) &&
            str(t.anchor) &&
            Number.isFinite(Date.parse(t.anchor))) &&
        Array.isArray(controls) &&
        controls.length <= 2 &&
        new Set(controls).size === controls.length &&
        controls.every((c) =>
          validControl(s.id, s.revision, s.generation, c),
        ) &&
        Array.isArray(history) &&
        history.length <= 20 &&
        history.every(
          (e) => obj(e) && stamp(e.at) && str(e.operation) && digest(e.receipt),
        ) &&
        Array.isArray(daily) &&
        daily.length <= 14 &&
        daily.every(
          (d) =>
            Array.isArray(d) &&
            d.length === 4 &&
            d.every(safe) &&
            d[2] + d[3] <= d[1],
        )
      );
    })
  );
}
