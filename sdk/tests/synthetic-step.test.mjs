import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";
const { outputFiles } = await build({
  entryPoints: [
    fileURLToPath(new URL("../embed/synthetic-step.ts", import.meta.url)),
  ],
  write: false,
  bundle: true,
  format: "esm",
  platform: "browser",
});
const { runStep } = await import(
  "data:text/javascript;base64," +
    Buffer.from(outputFiles[0].contents).toString("base64")
);
const detail = {
  application: "supply",
  capability: "read",
  input: "order",
  tasks: [
    {
      application: "supply",
      capability: "reserve",
      inputOutput: "reservation",
    },
  ],
};
const expected = { order: "A", quantity: 4 };
const step = {
  actor: "operator",
  task: "reservation",
  expected,
  label: "Reserve",
};
function fixture() {
  const effects = [];
  const client = {
    identity: async () => "operator",
    workScreen: async () => ({
      spec: {
        elements: {
          card: { props: { title: "Depot" } },
          status: { props: { label: "Automation enabled" } },
        },
      },
    }),
    invoke: async ({ capability }) =>
      capability === "read"
        ? {
            status: "completed",
            output_json: JSON.stringify({
              reservation: JSON.stringify(expected),
            }),
          }
        : { status: "waiting", execution: "test", revision: 3 },
    presentation: async () => ({
      revision: 3,
      actions: [{ label: "Reserve", reference: "current" }],
    }),
    performPresentationAction: async (...args) => {
      effects.push(args.slice(0, 2));
      return { status: "completed" };
    },
  };
  const run = (instruction = step) =>
    runStep(
      client,
      "operator",
      { caseId: "A", subject: "Depot", steps: [instruction] },
      0,
      detail,
      new AbortController().signal,
    );
  return { client, run, effects };
}
test("an unrelated synthetic participant acts on one exact live offer", async () => {
  const { run, effects } = fixture();
  await run();
  assert.deepEqual(effects, [["test", "current"]]);
});
test("wrong actor, changed instructions, stale action and conflicting findings stop before effects", async () => {
  for (const change of [
    { actor: "vendor" },
    { expected: { ...expected, quantity: 5 } },
    { label: "Release" },
    {
      findings: {
        application: "supply",
        capability: "read",
        expected: { verified: "YES" },
      },
    },
  ]) {
    const { run, effects } = fixture();
    await assert.rejects(run({ ...step, ...change }));
    assert.deepEqual(effects, []);
  }
  const { client, run, effects } = fixture();
  client.presentation = async () => ({
    revision: 2,
    actions: [{ label: "Reserve", reference: "old" }],
  });
  await assert.rejects(run());
  assert.deepEqual(effects, []);
});
test("no retry when confirmation is lost", async () => {
  const { client, run, effects } = fixture();
  client.performPresentationAction = async () => {
    effects.push("attempt");
    throw Error("disconnected");
  };
  await assert.rejects(run());
  assert.equal(effects.length, 1);
});
