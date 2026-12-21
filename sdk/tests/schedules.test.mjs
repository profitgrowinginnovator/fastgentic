import { test } from "node:test";
import assert from "node:assert/strict";
import { FastgenticClient } from "@fastgentic/client";
const status = {
  id: "daily",
  revision: 4,
  generation: 2,
  state: "active",
  target: "flow",
  reference: "send",
  digest: "a".repeat(64),
  trigger: { type: "once", at: "2027-01-01T08:00:00Z" },
  last_ms: null,
  next_ms: 1798790400000,
  receipt: null,
  last_result: null,
  error: null,
};
const item = {
  label: "Daily notifications",
  view: { status, history: [], daily: [], controls: ["pause", "cancel"] },
};
const page = {
  schema: 1,
  as_of: Date.now(),
  items: [item],
  layout: ["chart", "records"],
};
function client(fn) {
  return new FastgenticClient({
    endpoint: "https://fixture.invalid/",
    getAccessToken: async () => "fixture",
    fetch: async (url, options) => {
      assert.equal(url.pathname, "/schedules");
      assert.equal(options.headers.Authorization, "Bearer fixture");
      return fn(JSON.parse(options.body));
    },
  });
}
test("schedule controls send only the signed identity and observed revision", async () => {
  const calls = [];
  const api = client((body) => {
    calls.push(body);
    return Response.json(body.op === "list" ? page : { updated: true });
  });
  const data = await api.schedules();
  await api.controlSchedule(data.items[0].view.status, "pause");
  await assert.rejects(api.controlSchedule(status, "approve"));
  await assert.rejects(
    api.controlSchedule({ ...status, generation: 0 }, "cancel"),
  );
  assert.deepEqual(calls, [
    { op: "list" },
    {
      op: "control",
      id: "daily",
      revision: 4,
      generation: 2,
      control: "pause",
    },
  ]);
});
test("schedule reads reject unknown versions, duplicate records, unsupported layouts and invalid grants", async () => {
  for (const change of [
    { schema: 2 },
    { layout: ["script"] },
    { layout: ["records", "records"] },
    { items: [item, item] },
    { items: [{ ...item, view: { ...item.view, controls: ["decide"] } }] },
    { items: [{ ...item, view: { ...item.view, daily: [[0, 2, 2, 1]] } }] },
  ]) {
    await assert.rejects(
      client(() => Response.json({ ...page, ...change })).schedules(),
      /Unsupported schedule/,
    );
  }
});
test("a stale control is never replayed automatically", async () => {
  let calls = 0;
  await assert.rejects(
    client(() => {
      calls++;
      return new Response(null, { status: 409 });
    }).controlSchedule(status, "pause"),
    (e) => e.status === 409,
  );
  assert.equal(calls, 1);
});
