// Independent text-only MCP client. Exercise the role's entire advertised surface.
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { host } from "../house-buying/deploy.mjs";
import { read } from "../travel/runtime.mjs";
const [path, phase] = process.argv.slice(2);
if (!path || !["pending", "authorised"].includes(phase))
  throw Error("Supply SELLER_WORKSPACE pending|authorised");
const work = resolve(path),
  { origin, token } = read(join(work, "buyer-response-peer.json"));
const url = new URL("/mcp", origin);
assert.equal(url.hostname, "127.0.0.1");
const run = host(
  join(work, "sellerfirm"),
  "run",
  "mcp_reader",
  "mcp",
  "adapter.mcp@1",
  { listen: url.host },
);
async function check() {
  const signal = AbortSignal.timeout(45000);
  // A valid credential for A2A grants no access to the MCP reader.
  const other = read(join(work, "buyer-peer.json")).token;
  while (true) {
    try {
      const denied = await fetch(url, {
        method: "POST",
        headers: { Authorization: "Bearer " + other },
        body: "{}",
        signal,
        redirect: "error",
      });
      assert.equal(denied.status, 403);
      break;
    } catch (err) {
      if (err.cause?.code !== "ECONNREFUSED") throw err;
      await delay(100, undefined, { signal });
    }
  }
  const client = new Client({ name: "buyer-response-check", version: "1" });
  const transport = new StreamableHTTPClientTransport(url, {
    requestInit: {
      headers: { Authorization: "Bearer " + token },
      redirect: "error",
    },
  });
  try {
    await client.connect(transport);
    const tools = await client.listTools();
    assert.deepEqual(
      tools.tools.map((t) => t.name),
      ["enquiry_inbox"],
    );
    assert.deepEqual((await client.listResources()).resources, []);
    const call = (name, args) => client.callTool({ name, arguments: args });
    await assert.rejects(call("authorise", {}));
    await assert.rejects(call("enquiry_inbox", { case_id: "other" }));
    const result = await call("enquiry_inbox", {});
    if (phase === "pending") {
      assert.equal(result.isError, true);
      assert.equal(result.structuredContent, undefined);
    } else {
      const data = result.structuredContent;
      assert.equal(data.case_id, "FG-CONV-001");
      assert.equal(data.subject, "extension-certificate");
      assert.equal(data.status, "authorised");
      assert.equal(data.revision, 3);
      assert.match(data.evidence, /^[a-f0-9]{64}$/);
      assert.deepEqual(JSON.parse(result.content[0].text), data);
    }
    console.log(
      phase,
      "reader listed one scoped tool; foreign credential, human action and case override denied;",
      phase === "pending"
        ? "unapproved record withheld"
        : "typed response and text agree on authorised revision 3",
    );
  } finally {
    try {
      await transport.terminateSession();
    } finally {
      await client.close();
    }
  }
}
await Promise.all([check(), run]);
