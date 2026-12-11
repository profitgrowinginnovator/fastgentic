import test from "node:test";
import assert from "node:assert/strict";
import { watchProjection } from "@fastgentic/client";
test("snapshot subscription coalesces duplicates, catches up after a transient read and stops on loss of authority", async () => {
  const rows = [
    { sequence: 1 },
    Object.assign(Error("Busy"), { status: 429 }),
    { sequence: 4 },
    { sequence: 4 },
    Object.assign(Error("Denied"), { status: 403 }),
  ];
  const seen = [];
  await assert.rejects(async () => {
    for await (const row of watchProjection(
      async () => {
        const r = rows.shift();
        if (r instanceof Error) throw r;
        return r;
      },
      1,
      new AbortController().signal,
      { intervalMs: 50, maxReads: 5 },
    ))
      seen.push(row.sequence);
  }, /Denied/);
  assert.deepEqual(seen, [4]);
  assert.equal(rows.length, 0);
});
test("a signed-out or expired subscription performs no further reads", async () => {
  const ctrl = new AbortController();
  let reads = 0;
  for await (const row of watchProjection(
    async () => ({ sequence: ++reads }),
    0,
    ctrl.signal,
    { intervalMs: 50 },
  )) {
    assert.equal(row.sequence, 1);
    ctrl.abort();
  }
  assert.equal(reads, 1);
});
