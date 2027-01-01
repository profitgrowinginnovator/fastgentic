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
const { runStep, interactiveSteps } = await import(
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

test("long findings resume the same execution and stop at waits or the bound", async () => {
  for (const end of ["completed", "waiting", "runnable"]) {
    const { client, run, effects } = fixture();
    let calls = 0,
      resumes = 0;
    client.invoke = async () => {
      calls++;
      return { status: "runnable", execution: "check", revision: 1 };
    };
    client.resume = async (id, signal, revision) => {
      assert.equal(id, "check");
      assert.equal(revision, ++resumes);
      return {
        status: resumes >= 12 ? end : "runnable",
        execution: id,
        revision: revision + 1,
        output_json: '{"stock":"MATCH"}',
      };
    };
    const result = run({
      actor: "operator",
      findings: { ...detail, expected: { stock: "MATCH" } },
    });
    if (end === "completed") await result;
    else await assert.rejects(result, /Unverified simulation instruction/);
    assert.equal(calls, 1);
    assert.equal(resumes, end === "runnable" ? 16 : 12);
    assert.deepEqual(effects, []);
  }
});

test("interactive routes cannot silently automate a person or loop after an effect", () => {
  const human = {
    id: "order",
    actor: "customer",
    decision: {
      choices: [
        { label: "Confirm order", action: "Confirm order", next: "reserve" },
      ],
    },
  };
  const plan = {
    steps: [human, { ...step, id: "reserve" }],
    interactive: {
      order: ["order", "reserve"],
      people: { customer: "Customer" },
      agents: { operator: "Operator" },
      prompts: [],
    },
  };
  assert.deepEqual(interactiveSteps(plan), plan.steps);
  for (const change of [
    { decision: undefined },
    { actor: "unknown" },
    { decision: { choices: [{ action: "Confirm order", next: "order" }] } },
    { decision: { choices: [{ action: null }] } },
  ]) {
    assert.throws(
      () =>
        interactiveSteps({
          ...plan,
          steps: [{ ...human, ...change }, plan.steps[1]],
        }),
      /Unverified/,
    );
  }
});

test("both firms require complete findings without undeclared conflicts", async () => {
  const { readFileSync } = await import("node:fs");
  const read = (name) =>
    JSON.parse(
      readFileSync(
        new URL(
          `../../examples/house-buying-assisted/${name}.json`,
          import.meta.url,
        ),
        "utf8",
      ),
    );
  const plan = read("simulation");
  const { capabilities } = read("review");
  const checks = plan.steps.filter((item) => item.findings);
  assert.equal(checks.length, 2);
  for (const { findings } of checks) {
    const { expected } = findings;
    assert.deepEqual(
      Object.keys(capabilities[findings.capability].config.outputs).sort(),
      Object.keys(expected).sort(),
    );
    const { document, ...rest } = expected;
    const { client, run, effects } = fixture();
    const verify = (output, contract = findings) => {
      client.invoke = async () => ({
        status: "completed",
        output_json: JSON.stringify(output),
      });
      return run({ actor: "operator", findings: contract });
    };
    await verify({ ...rest, document: document + "\n" });
    for (const output of [
      rest,
      { ...expected, conflict: "YES" },
      { ...rest, document: "UNKNOWN" },
      { ...rest, document: "", terms: "NO" },
      null,
      [],
    ]) {
      await assert.rejects(verify(output), /Unverified/);
    }
    await assert.rejects(
      verify({}, { ...findings, expected: {} }),
      /Unverified/,
    );
    assert.deepEqual(effects, []);
  }
});
