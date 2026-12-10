// Exercise the installed signed application against a deliberately faulty supplier.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer } from "node:http";
import { once } from "node:events";
import { serveFixture } from "./fixture-http.mjs";
import { preparePropertyServices } from "./property-workspace.mjs";
import { invokeScoped } from "../scoped-invocation.mjs";

const work = mkdtempSync(join(tmpdir(), "fastgentic-supplier-faults-"));
let listener;
try {
  await preparePropertyServices(work);
  const config = JSON.parse(readFileSync(join(work, "bank/service.json")));
  let fault,
    calls = 0;
  listener = serveFixture(config, async (req, res) => {
    let body = "";
    for await (const chunk of req) body += chunk;
    const { method, id, params } = JSON.parse(body);
    const rpc = (result) => JSON.stringify({ jsonrpc: "2.0", id, result });
    if (method === "initialize") {
      res
        .writeHead(200, { "Content-Type": "application/json" })
        .end(rpc({ protocolVersion: params.protocolVersion }));
      return;
    }
    if (method === "notifications/initialized") {
      res.writeHead(202).end();
      return;
    }
    calls++;
    const result = {
      structuredContent: {
        ...params.arguments,
        approved_pence: 10,
        price_pence: 20,
      },
      content: [],
    };
    if (fault === "rate limit") {
      res.writeHead(429, { "Retry-After": "1" }).end();
      return;
    }
    if (fault === "lost response") {
      req.socket.destroy();
      return;
    }
    if (fault === "duplicate response") {
      const frame = "data: " + rpc(result) + "\n\n";
      res
        .writeHead(200, { "Content-Type": "text/event-stream" })
        .end(frame + frame);
      return;
    }
    if (fault === "wrong case")
      result.structuredContent.case_id = "another-case";
    if (fault === "additional field")
      result.structuredContent.private_note = "synthetic";
    if (fault === "wrong type") result.structuredContent.price_pence = "20";
    res
      .writeHead(200, { "Content-Type": "application/json" })
      .end(fault === "malformed JSON" ? "{" : rpc(result));
  });
  await once(listener, "listening");
  const invoke = () =>
    invokeScoped(work, "propertyservices", "bank", "get_mortgage_status", {
      case_id: config.case_id,
      revision: 2,
    });
  assert.equal((await invoke()).price_pence, 20);
  for (fault of [
    "malformed JSON",
    "wrong case",
    "additional field",
    "wrong type",
    "duplicate response",
    "rate limit",
    "lost response",
  ]) {
    const before = calls;
    await assert.rejects(invoke());
    assert.equal(
      calls - before,
      1,
      "a failed call must not be replayed automatically",
    );
    console.log(fault + " rejected after one wire call");
  }
  const configPath = join(work, "peers/bank/connection.json");
  const connection = JSON.parse(readFileSync(configPath));
  let forbiddenConnections = 0;
  const forbidden = createServer((req, res) => res.writeHead(403).end());
  forbidden.on("connection", () => forbiddenConnections++);
  forbidden.listen(0, "127.0.0.1");
  await once(forbidden, "listening");
  try {
    writeFileSync(
      configPath,
      JSON.stringify({
        ...connection,
        address: "127.0.0.1:" + forbidden.address().port,
      }),
    );
    await assert.rejects(invoke());
    assert.equal(forbiddenConnections, 0);
    console.log("ungranted destination received zero connections");
  } finally {
    await new Promise((resolve) => forbidden.close(resolve));
  }
  writeFileSync(configPath, JSON.stringify(connection));
  await new Promise((resolve) => listener.close(resolve));
  listener = undefined;
  await assert.rejects(invoke());
  console.log("unavailable service rejected");
} finally {
  if (listener) await new Promise((resolve) => listener.close(resolve));
  rmSync(work, { recursive: true, force: true });
}
