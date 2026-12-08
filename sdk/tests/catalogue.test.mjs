import { ComponentCatalogue } from "@fastgentic/client";
import assert from "node:assert/strict";
import { test } from "node:test";

test("only installed component versions can render and dispatch validated actions", async () => {
  const catalogue = new ComponentCatalogue();
  const calls = [];
  const definition = {
    name: "NetworkTopology",
    version: 2,
    parseProps: (p) => {
      if (typeof p?.node !== "string" || !/^edge-[a-z]$/.test(p.node))
        throw new Error("Invalid node");
      return { node: p.node };
    },
    parseAction: (a) => {
      if (a !== "read") throw new Error("Unknown action");
      return a;
    },
    render: (props, submit) => ({ ...props, submit }),
    submit: async (a) => {
      calls.push(a);
    },
  };
  catalogue.register(definition);
  assert.deepEqual(catalogue.supported(), ["NetworkTopology@2"]);
  const spec = {
    name: "NetworkTopology",
    version: 2,
    props: { node: "edge-a" },
  };
  const view = catalogue.render(JSON.stringify(spec));
  assert.equal(view.node, "edge-a");
  await view.submit("read");
  await assert.rejects(view.submit("grant"), /Unknown action/);
  assert.deepEqual(calls, ["read"]);
  for (const invalid of [
    { ...spec, version: 1 },
    { ...spec, name: "Approval" },
    { ...spec, props: { node: 7 } },
    { ...spec, fallback: "skip" },
  ])
    assert.throws(() => catalogue.render(JSON.stringify(invalid)));
  assert.throws(() => catalogue.register(definition));
  assert.throws(() =>
    catalogue.render(JSON.stringify({ ...spec, props: Array(1100).fill(1) })),
  );
});
