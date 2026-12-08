import { ComponentCatalogue, FastgenticClient } from "@fastgentic/client";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
const client = new FastgenticClient({
  endpoint: process.env.FASTGENTIC_ENDPOINT,
  allowLocalHttp: true,
  getAccessToken: async () =>
    (await readFile(process.env.FASTGENTIC_TOKEN_FILE, "utf8")).trim(),
});
// Installed customer code maps one validated control to one public capability.
let parent;
assert.deepEqual(await client.discover(), [
  "dispatch.lookup",
  "network.topology",
  "onboarding.start",
]);
const catalogue = new ComponentCatalogue();
catalogue.register({
  name: "NetworkTopology",
  version: 1,
  parseProps(props) {
    if (props?.label !== "Lookup") throw new Error("Invalid control label");
    return { label: props.label };
  },
  parseAction(action) {
    if (action?.node !== "edge-a") throw new Error("Invalid node");
    return { node: action.node };
  },
  render: (props, submit) => ({ label: props.label, press: submit }),
  async submit(input) {
    parent = await client.invoke({
      application: "dispatch",
      capability: "lookup",
      input,
    });
  },
});
assert.deepEqual(
  await client.negotiate(["NetworkTopology@1", "NetworkTopology@2"]),
  ["NetworkTopology@2"],
);
assert.deepEqual(await client.negotiate(catalogue.supported()), [
  "NetworkTopology@1",
]);
await assert.rejects(client.negotiate(["Text@1"]), (e) => e.status === 426);
console.log(
  "Catalogue selected supported current and older controls; missing required control returned upgrade required",
);
const control = catalogue.render(
  JSON.stringify({
    name: "NetworkTopology",
    version: 1,
    props: { label: "Lookup" },
  }),
);
await assert.rejects(control.press({ node: "unknown" }));
await control.press({ node: "edge-a" });
assert.equal(parent.status, "waiting");
assert.ok(parent.subscription.startsWith("child:"));
const initialHistory = await client.history(parent.execution);
assert.ok(
  initialHistory.events.length &&
    initialHistory.cursor &&
    !initialHistory.reset,
);
const subscription = client.subscribe(parent.execution, {
  after: initialHistory.cursor,
});
assert.equal((await subscription.next()).value.snapshot.status, "waiting");
const child = await client.resume(parent.subscription.slice(6));
assert.equal(child.status, "completed");
const done = await client.resume(parent.execution);
assert.equal(done.status, "completed");
assert.ok(done.revision > parent.revision);
assert.equal(JSON.parse(done.output_json).engineer, "field-tech");
console.log(
  "signed delegated execution resumed from revision",
  parent.revision,
  "to",
  done.revision,
);

assert.deepEqual((await subscription.next()).value.snapshot, done);
assert.equal((await subscription.next()).done, true);
const restoredClient = new FastgenticClient({
  endpoint: process.env.FASTGENTIC_ENDPOINT,
  allowLocalHttp: true,
  getAccessToken: async () =>
    (await readFile(process.env.FASTGENTIC_TOKEN_FILE, "utf8")).trim(),
});
assert.deepEqual(await restoredClient.snapshot(parent.execution), done);
assert.deepEqual(await restoredClient.snapshot(parent.execution), done);
await assert.rejects(
  restoredClient.snapshot("unknown-id"),
  (e) => e.status === 404,
);
console.log(
  "Fresh SDK recovered terminal state; repeated snapshots preserved revision",
  done.revision,
);
const replay = await restoredClient.history(
  parent.execution,
  initialHistory.cursor,
);
assert.deepEqual(replay.snapshot, done);
assert.ok(replay.events.length && !replay.reset && !replay.more);
assert.ok(
  !replay.events.some((e) => initialHistory.events.some((p) => e.id === p.id)),
);
assert.deepEqual(
  await restoredClient.history(parent.execution, initialHistory.cursor),
  replay,
);
const caughtUp = await restoredClient.history(parent.execution, replay.cursor);
assert.deepEqual(caughtUp.events, []);
const gap = await restoredClient.history(
  parent.execution,
  "expired-or-unrelated",
);
assert.equal(gap.reset, true);
assert.deepEqual(gap.snapshot, done);
assert.equal(gap.cursor, replay.cursor);
console.log(
  "Real signed history: replay after reconnect, duplicate page, caught-up cursor and gap recovery passed.",
);
const waiting = await client.invoke({
  application: "dispatch",
  capability: "lookup",
  input: { node: "edge-a" },
});
assert.equal(waiting.status, "waiting");
await assert.rejects(client.cancel(waiting.execution, waiting.revision - 1));
const cancelled = await client.cancel(waiting.execution, waiting.revision);
assert.equal(cancelled.status, "cancelled");
await assert.rejects(client.cancel(waiting.execution, waiting.revision));
console.log(
  "cancelled caller-owned lookup at revision",
  cancelled.revision,
  "stale revision rejected",
);
