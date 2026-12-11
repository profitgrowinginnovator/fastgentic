import test from "node:test";
import assert from "node:assert/strict";
import { auditedFetch } from "../../examples/protocol-audit.mjs";
test("actual protocol metadata is retained while auth, params and payloads are discarded", async () => {
  const events = [];
  const request = auditedFetch({
    origin: "https://peer.test",
    protocol: "A2A",
    record: async (e) => events.push(e),
    fetchImpl: async (_input, init) => {
      assert.equal(init.redirect, "error");
      return Response.json(
        { secret: "private-output" },
        { status: 200, headers: { "A2A-Version": "1.0" } },
      );
    },
  });
  await request("https://peer.test/rpc", {
    headers: { Authorization: "Bearer private-token" },
    body: JSON.stringify({
      method: "SendMessage",
      params: {
        message: {
          messageId: "local-12-12345-enquiry",
          parts: [{ text: "private-input" }],
        },
      },
    }),
  });
  assert.equal(events[0].method, "SendMessage");
  assert.equal(events[0].version, "1.0");
  assert.equal(events[0].execution, "local-12-12345");
  assert.equal(events[0].status, 200);
  assert.ok(events[0].duration_ms >= 0);
  assert.doesNotMatch(
    JSON.stringify(events),
    /private-token|private-input|private-output|Authorization|parts/,
  );
  await assert.rejects(request("https://elsewhere.test", {}));
});
test("unknown response status and protocol version remain unavailable after a transport failure", async () => {
  const events = [];
  const request = auditedFetch({
    origin: "https://peer.test",
    protocol: "MCP",
    record: async (e) => events.push(e),
    fetchImpl: async () => {
      throw new Error("lost response");
    },
  });
  await assert.rejects(request("https://peer.test/mcp", { body: "{}" }));
  assert.equal(events[0].status, null);
  assert.equal(events[0].version, "Unavailable");
});
