// The shared browser is a control and observation client. The installed
// gateway tests own the instruction, live offer and conflict checks.
import test from "node:test";
import assert from "node:assert/strict";
import { FastgenticClient } from "@fastgentic/client";

const progress = {
  phase: "active",
  revision: 7,
  index: 2,
  history: ["Stock checked"],
  interactive: true,
  busy: false,
  hold: null,
};
function fixture(receipt) {
  const calls = [];
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "unit-test",
    fetch: async (url, options) => {
      assert.equal(new URL(url).pathname, "/rehearsal");
      assert.equal(
        options.headers.authorization ?? options.headers.Authorization,
        "Bearer unit-test",
      );
      calls.push(JSON.parse(options.body));
      return Response.json(receipt);
    },
  });
  return { calls, client };
}
test("a participant submits only a revision and choice against an installed plan", async () => {
  const { calls, client } = fixture(progress);
  const receipt = await client.rehearsal({ op: "join" });
  assert.equal(receipt.history[0], "Stock checked");
  await client.rehearsal({
    op: "choose",
    revision: receipt.revision,
    choice: 0,
  });
  assert.deepEqual(calls, [
    { op: "join" },
    { op: "choose", revision: 7, choice: 0 },
  ]);
});
test("a malformed response never causes an automatic retry", async () => {
  for (const patch of [
    { index: -1 },
    { revision: 0.5 },
    { phase: "unknown" },
    { history: [{}] },
    { interactive: 1 },
    { busy: null },
    { hold: {} },
  ]) {
    const { calls, client } = fixture({ ...progress, ...patch });
    await assert.rejects(client.rehearsal({ op: "start", revision: 0 }));
    assert.equal(calls.length, 1);
  }
});
