// Kill the isolated host after the supplier commits, then reconcile its unknown effects.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";
import { openSession, read, write, release } from "../runtime.mjs";
import { reconcile } from "../mcp/reconcile.mjs";

const work = mkdtempSync(join(tmpdir(), "travel-recovery-"));
const case_id = "CRASHNATIVE";
let site, task;
async function drive(until) {
  for (let i = 0; i < 32; i++) {
    const row = await site.call("resume", "execute", "api", task);
    if (row.status !== "runnable") {
      assert.equal(row.subscription, until);
      return row;
    }
  }
  throw new Error("transition budget exceeded");
}
async function deliver(actor, rev, sub, choice) {
  return site.call(
    "deliver",
    "execute",
    actor,
    task,
    String(rev),
    sub,
    task + "-" + actor,
    { choice },
  );
}
function query(file, sql, ...args) {
  const db = new DatabaseSync(join(site.dir, file), { readOnly: true });
  try {
    return db.prepare(sql).all(...args);
  } finally {
    db.close();
  }
}
try {
  site = await openSession(work, "centre");
  write(join(site.dir, "booking.json"), {
    ...read(join(site.dir, "booking.json")),
    crash_probe: true,
  });
  await site.services();
  const submission = await site.a2a("SendMessage", {
    configuration: { returnImmediately: true },
    message: {
      messageId: case_id,
      role: "ROLE_USER",
      parts: [{ text: "I need to leave after 17:00." }],
    },
  });
  task = submission.task.id;
  write(join(site.dir, "browser-case.json"), { case: case_id, task });
  const traveller = await drive("traveller_decision");
  await deliver(
    "traveller",
    traveller.revision,
    "traveller_decision",
    "flight-1930",
  );
  const manager = await drive("manager_decision");
  await site.close();
  site = null;
  site = await openSession(work, "centre");
  await site.services();
  const restored = await site.snapshot(task);
  assert.equal(restored.revision, manager.revision);
  assert.equal(restored.subscription, "manager_decision");
  await deliver("manager", restored.revision, "manager_decision", "approve");
  const bookings = () =>
    query(
      "bookings.sqlite",
      "SELECT option FROM bookings WHERE case_id=?",
      case_id,
    ).map((r) => r.option);
  for (let i = 0; i < 24 && !bookings().length; i++) {
    const proc = spawn(
      join(release(), "fastgentic-host"),
      ["resume", join(site.dir, "execute.json"), "api", task],
      { stdio: "ignore", env: { ...process.env, RAYON_NUM_THREADS: "4" } },
    );
    const end = once(proc, "exit");
    const deadline = Date.now() + 180000;
    try {
      while (
        proc.exitCode === null &&
        proc.signalCode === null &&
        !bookings().length &&
        Date.now() < deadline
      )
        await sleep(100);
      if (proc.exitCode !== null) {
        assert.equal(proc.exitCode, 0);
        continue;
      }
      assert.deepEqual(bookings(), ["flight-1930"]);
      proc.kill("SIGKILL");
      await end;
    } finally {
      if (proc.exitCode === null && proc.signalCode === null) {
        proc.kill("SIGKILL");
        await end;
      }
    }
  }
  assert.deepEqual(bookings(), ["flight-1930"]);
  const [{ lease }] = query(
    "state/executions.sqlite",
    "SELECT json_extract(record,'$.lease_until') AS lease FROM executions WHERE id=?",
    task,
  );
  const remaining = Math.max(0, lease - Date.now() + 250);
  assert.ok(remaining <= 302000);
  await sleep(remaining);
  assert.equal(
    (await site.call("resume", "execute", "api", task)).subscription,
    "effects",
  );
  assert.equal((await reconcile(site)).reference, "DEMO-" + case_id);
  assert.equal((await drive(null)).status, "completed");
  assert.deepEqual(bookings(), ["flight-1930"]);
  const itinerary = async () => {
    const receipt = await site.call(
      "run",
      "execute",
      "api",
      "view_itinerary",
      "travel.view_itinerary@1",
      { case_id },
    );
    assert.equal(receipt.status, "completed");
    const record = JSON.parse(receipt.output_json);
    assert.equal(record.case_id, case_id);
    assert.equal(record.original_flight, "FG216");
    assert.equal(record.choice, "flight-1930");
    assert.equal(record.status, "booked");
    assert.equal(record.reference, "DEMO-" + case_id);
    assert.deepEqual(JSON.parse(record.history), [
      "case_opened",
      "research_completed",
      "awaiting_manager:flight-1930",
      "approved:flight-1930",
      "booked:flight-1930",
    ]);
    return record;
  };
  const recovered = await itinerary();
  await site.close();
  site = null;
  site = await openSession(work, "centre");
  await site.services();
  assert.equal((await site.snapshot(task)).status, "completed");
  assert.deepEqual(await itinerary(), recovered);
  assert.deepEqual(bookings(), ["flight-1930"]);
  console.log(
    "Recovered one supplier reservation and verified the signed itinerary and ordered history after restart",
  );
} finally {
  if (site) await site.close();
  rmSync(work, { recursive: true, force: true });
}
