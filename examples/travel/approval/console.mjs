import { mkdtempSync, existsSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline/promises";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { openSession, assets, read, write } from "../runtime.mjs";
process.umask(0o077);
const test = process.argv[2] === "test";
const resumeTest = test && process.argv[3] === "--resume";
if (resumeTest && !process.argv[4])
  throw Error("Supply the retained synthetic test directory");
const workspace = resumeTest
  ? resolve(process.argv[4])
  : test
    ? mkdtempSync(join(tmpdir(), "travel-"))
    : resolve(process.argv[3] ?? join(assets, "pr-15/session-native"));
async function journey(dir, answers) {
  const site = await openSession(dir, "approval");
  const terminal = createInterface({
    input: process.stdin,
    output: process.stdout,
  });
  terminal.once("SIGINT", () => process.kill(process.pid, "SIGINT"));
  try {
    await site.services();
    const bookmark = join(site.dir, "task.json");
    const task = existsSync(bookmark)
      ? read(bookmark)
      : (
          await site.a2a("SendMessage", {
            configuration: { returnImmediately: true },
            message: {
              messageId: "open-DEMO1",
              role: "ROLE_USER",
              parts: [{ text: "DEMO1" }],
            },
          })
        ).task;
    write(bookmark, task);
    for (let i = 0; i < 30; i++) {
      const state = await site.snapshot(task.id);
      if (state.status === "runnable") {
        await site.call("resume", "execute", "api", task.id);
        continue;
      }
      const observed = await site.a2a("GetTask", { id: task.id });
      if (state.status === "completed") {
        const output = JSON.parse(observed.artifacts[0].parts[0].text);
        if (answers) {
          const record = await site.itinerary("DEMO1");
          assert.equal(record.choice, output.choice);
          assert.equal(
            record.status,
            output.booking_status === "booked" ? "booked" : "rejected",
          );
          assert.equal(
            record.reference,
            record.status === "booked" ? "DEMO-DEMO1" : "",
          );
        }
        if (answers?.length) {
          assert.equal(output.choice, answers[0]);
          if (answers.length === 2) assert.equal(output.decision, answers[1]);
          answers.splice(0);
        }
        console.log(output);
        return output;
      }
      if (observed.status.state !== "TASK_STATE_INPUT_REQUIRED")
        throw new Error("Unexpected execution state " + state.status);
      const record = await site.itinerary("DEMO1");
      console.log(record.policy.text, record.explanation);
      const actor = {
        traveller_decision: "traveller",
        manager_decision: "manager",
      }[state.subscription];
      if (!actor) throw new Error("Unknown task");
      const choices =
        actor === "traveller"
          ? record.offers.map((o) => o.option)
          : ["approve", "reject"];
      let value;
      if (answers) {
        // A retained manager wait has already recorded the traveller choice.
        if (actor === "manager" && answers[0] === record.choice)
          answers.shift();
        value = answers.shift();
        assert.ok(choices.includes(value));
      } else {
        do {
          value = (
            await terminal.question(
              actor + " (" + [...choices, "cancel"].join(" / ") + "): ",
            )
          ).trim();
        } while (!choices.includes(value) && value !== "cancel");
      }
      if (value === "cancel") {
        assert.equal(
          (
            await site.call(
              "cancel",
              "execute",
              "api",
              task.id,
              String(state.revision),
            )
          ).status,
          "cancelled",
        );
        return;
      }
      const event = [
        task.id,
        String(state.revision),
        state.subscription,
        task.id + "-" + actor,
        { choice: value },
      ];
      if (answers) {
        await assert.rejects(
          site.call(
            "deliver",
            "execute",
            actor === "manager" ? "traveller" : "manager",
            ...event,
          ),
          (error) =>
            error.code === 1 &&
            error.stderr.trim() === "event delivery unavailable",
        );
        const unchanged = await site.snapshot(task.id);
        assert.equal(unchanged.revision, state.revision);
        assert.equal(unchanged.subscription, state.subscription);
        assert.equal(unchanged.status, state.status);
      }
      const delivered = await site.call("deliver", "execute", actor, ...event);
      if (answers)
        assert.deepEqual(
          await site.call("deliver", "execute", actor, ...event),
          delivered,
        );
    }
    throw new Error("Transition budget exceeded");
  } finally {
    terminal.close();
    await site.close();
  }
}
if (test) {
  try {
    for (const [n, answers] of [
      ["train", ["train-1840"]],
      ["approve", ["flight-1930", "approve"]],
      ["reject", ["flight-1930", "reject"]],
    ]) {
      const project = join(workspace, n),
        option = answers[0];
      const result = await journey(project, answers);
      assert.equal(answers.length, 0);
      assert.equal(result.choice, option);
      assert.equal(
        result.booking_status,
        n === "reject" ? "not_booked" : "booked",
      );
      assert.equal(JSON.parse(result.policy).id, "travel-fares");
      const dir = join(project, read(join(project, "session.json")).directory);
      const db = new DatabaseSync(join(dir, "bookings.sqlite"), {
        readOnly: true,
      });
      try {
        assert.deepEqual(
          db
            .prepare("SELECT option FROM bookings")
            .all()
            .map((r) => r.option),
          n === "reject" ? [] : [option],
        );
      } finally {
        db.close();
      }
      // Keep an independent read-only oracle for the historical case.
      const business = new DatabaseSync(join(dir, "sql/business.sqlite"), {
        readOnly: true,
      });
      try {
        const statement = readFileSync(
          new URL("../statements/read_case.sql", import.meta.url),
          "utf8",
        );
        const saved = business.prepare(statement).get("DEMO1");
        assert.equal(saved.choice, option);
        assert.equal(saved.status, n === "reject" ? "rejected" : "booked");
      } finally {
        business.close();
      }
    }
  } finally {
    if (!resumeTest) rmSync(workspace, { recursive: true, force: true });
  }
} else await journey(workspace);
