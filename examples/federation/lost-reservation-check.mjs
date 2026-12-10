// Drop one response after the real supplier has durably committed a reservation.
import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";
import { serveFixture } from "./fixture-http.mjs";
import { preparePropertyServices } from "./property-workspace.mjs";
import { invokeScoped } from "../scoped-invocation.mjs";
import { services } from "../services.mjs";
const work = mkdtempSync(join(tmpdir(), "fastgentic-lost-reservation-"));
const processes = services();
let proxy;
try {
  await preparePropertyServices(work);
  const path = join(work, "calendar/service.json");
  const config = JSON.parse(readFileSync(path));
  writeFileSync(path, JSON.stringify({ ...config, port: 0 }));
  const child = await processes.launch(
    process.execPath,
    [fileURLToPath(new URL("property-services.mjs", import.meta.url)), path],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const [address] = await once(child.stdout, "data", {
    signal: AbortSignal.timeout(10000),
  });
  const endpoint = address.toString().trim();
  assert.match(endpoint, /^http:\/\/127\.0\.0\.1:\d+\/mcp$/);
  let submissions = 0;
  let withheldReceipt;
  proxy = serveFixture(config, async (req, res) => {
    let body = "";
    for await (const part of req) body += part;
    const message = JSON.parse(body);
    const headers = {
      Authorization: "Bearer " + config.bearer,
      "Content-Type": "application/json",
      Accept: "application/json, text/event-stream",
    };
    if (req.headers["mcp-protocol-version"])
      headers["MCP-Protocol-Version"] = req.headers["mcp-protocol-version"];
    const reply = await fetch(endpoint, {
      method: "POST",
      headers,
      body,
      redirect: "error",
      signal: AbortSignal.timeout(5000),
    });
    const bytes = Buffer.from(await reply.arrayBuffer());
    if (
      message.method === "tools/call" &&
      message.params.name === "reserve_completion_slot" &&
      ++submissions === 1
    ) {
      assert.equal(
        JSON.parse(bytes).result.structuredContent.status,
        "reserved",
      );
      withheldReceipt = JSON.parse(bytes).result.structuredContent.receipt;
      req.socket.destroy();
      return;
    }
    res
      .writeHead(reply.status, {
        "Content-Type": reply.headers.get("content-type") ?? "application/json",
        "Content-Length": bytes.length,
      })
      .end(bytes);
  });
  await once(proxy, "listening");
  const invoke = (route, args) =>
    invokeScoped(work, "propertyservices", "calendar", route, {
      case_id: config.case_id,
      ...args,
    });
  const request = { day: 32, idempotency_key: "lost-slot" };
  assert.equal((await invoke("get_availability", { day: 32 })).available, true);
  await assert.rejects(invoke("reserve_completion_slot", request));
  assert.equal(submissions, 1);
  assert.match(withheldReceipt, /^demo-[a-f0-9]{32}$/);
  assert.equal(
    (await invoke("get_availability", { day: 32 })).available,
    false,
  );
  const recovered = await invoke("reserve_completion_slot", request);
  assert.equal(recovered.status, "reserved");
  assert.equal(recovered.receipt, withheldReceipt);
  const db = new DatabaseSync(join(work, "calendar/calendar.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(db.prepare("SELECT count(*) n FROM receipt").get().n, 1);
    assert.equal(
      db.prepare("SELECT reservation FROM slot WHERE day=32").get().reservation,
      recovered.receipt,
    );
  } finally {
    db.close();
  }
  console.log(
    "Response lost after commit; one original submission, availability reconciled, identical key recovered the sole supplier receipt.",
  );
} finally {
  try {
    if (proxy) await new Promise((resolve) => proxy.close(resolve));
  } finally {
    await processes.close();
    rmSync(work, { recursive: true, force: true });
  }
}
