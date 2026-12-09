import assert from "node:assert/strict";
import { join } from "node:path";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { read, sha } from "../runtime.mjs";
const ordered = (value) =>
  Array.isArray(value)
    ? value.map(ordered)
    : value !== null && typeof value === "object"
      ? Object.fromEntries(
          Object.keys(value)
            .sort()
            .map((k) => [k, ordered(value[k])]),
        )
      : value;
const bytes = (value) =>
  Array.from(Buffer.from(JSON.stringify(ordered(value))));
export async function reconcile(site) {
  const { task, case: case_id } = read(join(site.dir, "browser-case.json"));
  const snapshot = await site.snapshot(task);
  assert.equal(snapshot.status, "waiting");
  assert.equal(snapshot.subscription, "effects");
  const row = await site.call(
    "run",
    "execute",
    "api",
    "view_itinerary",
    "travel.view_itinerary@1",
    { case_id },
  );
  const record = JSON.parse(row.output_json);
  assert.equal(record.status, "approved");
  assert.ok(["train-1840", "flight-1930"].includes(record.choice));
  const cfg = read(join(site.dir, "booking.json"));
  const client = new Client({ name: "travel-reconciler", version: "1" });
  let evidence;
  try {
    await client.connect(
      new StreamableHTTPClientTransport(
        new URL("http://127.0.0.1:" + cfg.port + "/mcp"),
        {
          requestInit: {
            headers: { Authorization: "Bearer " + cfg.bearer },
            redirect: "error",
          },
        },
      ),
    );
    evidence = await client.callTool({
      name: "lookup_booking",
      arguments: { case_id },
    });
  } finally {
    await client.close();
  }
  assert.ok(!evidence.isError);
  const booking = evidence.structuredContent;
  assert.deepEqual(booking, {
    case_id,
    option: record.choice,
    reference: "DEMO-" + case_id,
  });
  const store = async (op, fields = {}) =>
    (
      await site.call(
        "run",
        "reconciler",
        "reconciler",
        "state",
        "local.execution-store@1",
        { op, id: task, ...fields },
      )
    ).value;
  const pending = await store("pending_effects");
  const expected = new Map([
    ["reserve", ["travel.reserve@1", { case_id }]],
    [
      "booking_supplier",
      [
        "local.mcp-client@1",
        {
          method: "tools/call",
          params: {
            name: "book_option",
            arguments: { case_id, option: record.choice },
          },
        },
      ],
    ],
  ]);
  const targets = pending.map((p) => p.target);
  assert.ok(targets.length > 0 && new Set(targets).size === targets.length);
  for (const effect of pending) {
    assert.equal(effect.state, "unknown");
    assert.ok(expected.has(effect.target));
    const [contract, input] = expected.get(effect.target);
    assert.equal(
      effect.input_digest,
      sha(JSON.stringify([effect.target, contract, bytes(input)])),
    );
  }
  pending.sort(
    (a, b) => Number(a.target === "reserve") - Number(b.target === "reserve"),
  );
  for (const p of pending) {
    const value =
      p.target === "reserve"
        ? { booking_status: "booked", reference: booking.reference }
        : evidence;
    await store("reconcile", {
      effect_id: p.effect_id,
      input_digest: p.input_digest,
      result_json: JSON.stringify({ completed: bytes(value) }),
      attestation: "supplier-" + booking.reference,
    });
  }
  assert.deepEqual(await store("pending_effects"), []);
  return booking;
}
