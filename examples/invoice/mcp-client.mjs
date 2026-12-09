// Run inside the prepared invoice MCP project with Node 24.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { setTimeout as delay } from "node:timers/promises";

const endpoint = "http://127.0.0.1:49408/mcp";
const version = "2025-11-25";
const headers = {
  authorization: `Bearer ${(await readFile(".fastgentic/mcp-token", "utf8")).trim()}`,
  accept: "application/json, text/event-stream",
  "content-type": "application/json"
};
const deadline = AbortSignal.timeout(60000);
let serial = 0;
async function send(method, payload) {
  const response = await fetch(endpoint, {
    method, headers, redirect: "error", signal: deadline,
    body: payload === undefined ? undefined : JSON.stringify(payload)
  });
  if (!response.ok) throw new Error(`MCP ${method} returned HTTP ${response.status}`);
  return response;
}
async function rpc(method, params) {
  const id = ++serial;
  const response = await send("POST", {jsonrpc: "2.0", id, method, params});
  if (method === "initialize") {
    const session = response.headers.get("mcp-session-id");
    assert.ok(session, "server omitted the session ID");
    headers["mcp-session-id"] = session;
    headers["mcp-protocol-version"] = version;
  }
  const body = await response.text();
  const data = response.headers.get("content-type")?.startsWith("text/event-stream")
    ? body.split(/\r?\n/).filter(line => line.startsWith("data:")).map(line => line.slice(5)).join("\n")
    : body;
  const message = JSON.parse(data);
  assert.equal(message.id, id);
  assert.ok(message.result, `MCP ${method} failed`);
  return message.result;
}
try {
  for (;;) {
    try {
      const result = await rpc("initialize", {protocolVersion: version, capabilities: {},
        clientInfo: {name: "invoice-example", version: "1"}});
      assert.equal(result.protocolVersion, version);
      break;
    } catch (error) {
      if (error.cause?.code !== "ECONNREFUSED" || deadline.aborted) throw error;
      await delay(500, undefined, {signal: deadline});
    }
  }
  await send("POST", {jsonrpc: "2.0", method: "notifications/initialized"});
  const {tools} = await rpc("tools/list", {});
  assert.deepEqual(tools.map(tool => tool.name), ["validate"]);
  assert.deepEqual((await rpc("resources/list", {})).resources, []);
  const result = await rpc("tools/call", {name: "validate", arguments: {approved: true}});
  assert.deepEqual(result.structuredContent, {approved: true});
  assert.deepEqual(JSON.parse(result.content[0].text), result.structuredContent);
  console.log(JSON.stringify(result.structuredContent));
} finally {
  if (headers["mcp-session-id"]) await send("DELETE");
}
