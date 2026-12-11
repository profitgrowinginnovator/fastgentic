import test from "node:test";
import assert from "node:assert/strict";
import { ScenarioSession, parseScenario } from "@fastgentic/client";
const manifest = (app) => ({
  schema_version: 1,
  id: app,
  seed: "test-1",
  reset_scope: "session-directory",
  fixture_notice: "Synthetic participants; no real effects.",
  simulated_effects: [],
  clock: "wall",
  actors: [{ id: "reviewer", actions: ["start", "finish"] }],
  actions: [
    {
      id: "start",
      actor: "reviewer",
      prompt: "Start review",
      pause: false,
      request: {
        kind: "invoke",
        application: app,
        capability: "review",
        input: {},
      },
      expected: ["waiting"],
    },
    {
      id: "finish",
      actor: "reviewer",
      prompt: "Human decision required",
      pause: true,
      request: { kind: "resume", from: "start" },
      expected: ["completed"],
    },
  ],
  max_actions: 2,
  deadline_ms: 1000,
});
const receipt = (status) => ({
  execution: "owned",
  status,
  revision: 1,
  output_json: null,
  subscription: null,
  failure: null,
});
test("invoice and network share a manifest runner with audited synthetic identity and explicit human pause", async () => {
  for (const app of ["invoice", "network"]) {
    const audit = [],
      calls = [];
    const session = new ScenarioSession(
      manifest(app),
      new Map([
        [
          "reviewer",
          {
            async invoke(r) {
              calls.push(r.application);
              return receipt("waiting");
            },
            async resume(id) {
              calls.push(id);
              return receipt("completed");
            },
          },
        ],
      ]),
      async (e) => audit.push(e),
    );
    session.resume();
    await session.autoplay();
    assert.deepEqual(calls, [app]);
    await session.act("finish");
    assert.deepEqual(calls, [app, "owned"]);
    assert.deepEqual(
      audit.map((e) => e.phase),
      ["intent", "receipt", "intent", "receipt"],
    );
    assert.ok(audit.every((e) => e.source === "synthetic-participant"));
    await assert.rejects(session.act("finish"));
    assert.equal(session.replay().source, "recorded-replay");
    assert.equal(calls.length, 2);
  }
});
test("uncertain outcomes halt instead of retrying a mutation", async () => {
  let calls = 0;
  const audit = [];
  const session = new ScenarioSession(
    manifest("invoice"),
    new Map([
      [
        "reviewer",
        {
          async invoke() {
            calls++;
            throw new Error("Connection lost");
          },
          async resume() {
            assert.fail();
          },
        },
      ],
    ]),
    async (e) => audit.push(e),
  );
  await assert.rejects(session.act("start"));
  await assert.rejects(session.act("start"));
  assert.equal(calls, 1);
  assert.deepEqual(
    audit.map((e) => e.phase),
    ["intent", "uncertain"],
  );
  assert.throws(() => session.resume());
});
test("unknown versions, actor policy escalation, references and unbounded budgets fail", () => {
  for (const modify of [
    (m) => (m.schema_version = 2),
    (m) => (m.deadline_ms = 0),
    (m) => (m.actions[0].actor = "operator"),
    (m) => (m.actions[1].request.from = "not-recorded"),
    (m) => (m.actors[0].actions = []),
    (m) => (m.reset_scope = "all-visitors"),
  ]) {
    const m = manifest("network");
    modify(m);
    assert.throws(() => parseScenario(m));
  }
});
test("cancellation before intent performs no operation or audit", async () => {
  const session = new ScenarioSession(
    manifest("invoice"),
    new Map([
      [
        "reviewer",
        {
          async invoke() {
            assert.fail();
          },
          async resume() {
            assert.fail();
          },
        },
      ],
    ]),
    async () => assert.fail(),
  );
  await assert.rejects(session.act("start", AbortSignal.abort()));
});

test("caller mutations cannot change the active scenario policy", () => {
  const m = manifest("invoice");
  const session = new ScenarioSession(
    m,
    new Map([["reviewer", { invoke() {}, resume() {} }]]),
    async () => {},
  );
  m.actions[0].actor = "operator";
  assert.equal(session.manifest.actions[0].actor, "reviewer");
  assert.throws(() => (session.manifest.actions[0].actor = "operator"));
});
