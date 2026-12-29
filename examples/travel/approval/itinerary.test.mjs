import assert from "node:assert/strict";
import { test } from "node:test";
import { EventEmitter } from "node:events";
import { mkdtempSync, existsSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { setTimeout as sleep } from "node:timers/promises";
import { itineraryRecord, native, supplierReady } from "../runtime.mjs";

const row = {
  case_id: "A",
  history: '["opened","approved","booked"]',
  policy: '{"id":"travel-fares"}',
  offers: '[{"option":"flight-1930"}]',
  reference: "DEMO-A",
};
const receipt = (changes) => ({
  status: "completed",
  output_json: JSON.stringify({ ...row, ...changes }),
});

test("one itinerary read preserves ordered history, policy and offers", () => {
  assert.deepEqual(itineraryRecord(receipt(), "A"), {
    ...row,
    history: ["opened", "approved", "booked"],
    policy: { id: "travel-fares" },
    offers: [{ option: "flight-1930" }],
  });
});

test("reject incomplete, mismatched and malformed itinerary responses without disclosing data", () => {
  for (const invalid of [
    { ...receipt(), status: "waiting" },
    { ...receipt(), output_json: "private itinerary" },
    receipt({ case_id: "B" }),
    receipt({ history: "[1]" }),
    receipt({ offers: "{}" }),
    receipt({ policy: "null" }),
    receipt({ policy: "[]" }),
    receipt({ policy: "private policy" }),
  ])
    assert.throws(() => itineraryRecord(invalid, "A"), {
      message: /^(Incomplete itinerary read|Invalid itinerary projection)$/,
    });
});

function supplier() {
  return Object.assign(new EventEmitter(), {
    stdout: new EventEmitter(),
    exitCode: null,
    signalCode: null,
  });
}

test("supplier readiness requires the complete configured endpoint", async () => {
  const peer = supplier();
  const ready = supplierReady(peer, 1234);
  peer.stdout.emit("data", Buffer.from("http://127."));
  peer.stdout.emit("data", Buffer.from("0.0.1:1234/mcp\n"));
  await ready;
  assert.equal(peer.listenerCount("exit"), 0);
  assert.equal(peer.stdout.listenerCount("data"), 0);
});

test("unexpected output, early exit and silence fail closed", async () => {
  const peer = supplier();
  const wrong = supplierReady(peer, 1234);
  peer.stdout.emit("data", Buffer.from("http://127.0.0.1:1235/mcp\n"));
  await assert.rejects(wrong, /Unexpected supplier address/);
  const exited = supplierReady(peer, 1234);
  peer.emit("exit", 1);
  await assert.rejects(exited, /failed to start/);
  await assert.rejects(supplierReady(peer, 1234, 5), /timed out/);
  assert.equal(peer.listenerCount("exit"), 0);
  assert.equal(peer.stdout.listenerCount("data"), 0);
});

test("native cancellation waits for a delayed child shutdown", async () => {
  const dir = mkdtempSync(join(tmpdir(), "travel-cancel-"));
  const controller = new AbortController();
  const script = `
    const fs = require("node:fs");
    process.on("SIGTERM", () => setTimeout(() => {
      fs.writeFileSync("stopped", "");
      process.exit(0);
    }, 150));
    setInterval(() => {}, 1000);
    fs.writeFileSync("ready", "");
  `;
  const task = native(process.execPath, ["-e", script], {
    cwd: dir,
    signal: controller.signal,
  });
  const cancelled = assert.rejects(task, { name: "AbortError" });
  try {
    for (let i = 0; i < 500 && !existsSync(join(dir, "ready")); i++)
      await sleep(20);
    assert.ok(existsSync(join(dir, "ready")));
    controller.abort();
    await cancelled;
    assert.ok(existsSync(join(dir, "stopped")));
  } finally {
    controller.abort();
    await task.catch(() => {});
    rmSync(dir, { recursive: true, force: true });
  }
});
