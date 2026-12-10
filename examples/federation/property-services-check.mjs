import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { services } from "../services.mjs";
const work = mkdtempSync(join(tmpdir(), "fastgentic-property-services-")),
  case_id = "FG-CONV-001",
  artifact = "a".repeat(64);
async function exercise(service, check) {
  const bearer = randomBytes(32).toString("hex"),
    config = join(work, service + ".json"),
    procs = services();
  writeFileSync(config, JSON.stringify({ service, bearer, case_id, port: 0 }), {
    mode: 0o600,
  });
  const client = new Client({ name: "property-client", version: "1" });
  try {
    const server = await procs.launch(
      process.execPath,
      [
        fileURLToPath(new URL("property-services.mjs", import.meta.url)),
        config,
      ],
      { stdio: ["ignore", "pipe", "inherit"] },
    );
    const url = await Promise.race([
      once(server.stdout, "data", { signal: AbortSignal.timeout(10000) }).then(
        ([v]) => v.toString().trim(),
      ),
      once(server, "exit").then(() => {
        throw Error("Fixture exited before listening");
      }),
    ]);
    assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/mcp$/);
    assert.equal(
      (
        await fetch(url, {
          method: "POST",
          body: "{}",
          signal: AbortSignal.timeout(3000),
        })
      ).status,
      403,
    );
    await client.connect(
      new StreamableHTTPClientTransport(new URL(url), {
        requestInit: { headers: { Authorization: "Bearer " + bearer } },
      }),
    );
    const names = (await client.listTools()).tools.map((t) => t.name);
    const call = (name, input = {}) =>
      client.callTool({ name, arguments: { case_id, ...input } });
    const ok = async (name, input) => {
      const r = await call(name, input);
      assert.ok(!r.isError, JSON.stringify(r.content));
      assert.equal(r.structuredContent.case_id, case_id);
      return r.structuredContent;
    };
    await check(ok, call, names);
    console.log(service, names.sort().join(","));
  } finally {
    try {
      await client.close();
    } finally {
      await procs.close();
    }
  }
}
try {
  await exercise("search", async (ok, call) => {
    const args = { idempotency_key: "planning-1", search: "planning" };
    const a = await ok("order_search", args);
    assert.deepEqual(await ok("order_search", args), a);
    assert.ok(
      (await call("order_search", { ...args, search: "title" })).isError,
    );
    assert.equal(
      (await ok("search_status", { receipt: a.receipt })).status,
      "complete",
    );
    assert.equal(
      (await ok("get_search_report", { receipt: a.receipt })).report,
      a.report,
    );
    assert.ok(
      (
        await call("get_search_report", {
          case_id: "OTHER",
          receipt: a.receipt,
        })
      ).isError,
    );
  });
  await exercise("identity", async (ok) => {
    const a = await ok("request_check", {
      idempotency_key: "gift-1",
      evidence_digest: artifact,
    });
    assert.equal(
      (await ok("get_check_result", { receipt: a.receipt })).status,
      "human_review_required",
    );
  });
  await exercise("bank", async (ok) => {
    assert.equal(
      (await ok("get_mortgage_status", { revision: 2 })).price_pence,
      61500000,
    );
    assert.equal(
      (await ok("get_funds_confirmation", { revision: 2 })).confirmed_pence,
      50000000,
    );
    assert.equal(
      (
        await ok("verify_payment_details", {
          reference: "changed-bank-details",
        })
      ).matches,
      false,
    );
  });
  let booking;
  await exercise("calendar", async (ok, call) => {
    assert.equal((await ok("get_availability", { day: 32 })).available, true);
    booking = await ok("reserve_completion_slot", {
      day: 32,
      idempotency_key: "original",
    });
    assert.equal((await ok("get_availability", { day: 32 })).available, false);
    assert.ok(
      (
        await call("reserve_completion_slot", {
          day: 32,
          idempotency_key: "another",
        })
      ).isError,
    );
  });
  await exercise("calendar", async (ok) => {
    assert.deepEqual(
      await ok("reserve_completion_slot", {
        day: 32,
        idempotency_key: "original",
      }),
      booking,
    );
    const args = {
      idempotency_key: "cancel-original",
      reservation: booking.receipt,
    };
    assert.deepEqual(
      await ok("cancel_reservation", args),
      await ok("cancel_reservation", args),
    );
    assert.equal((await ok("get_availability", { day: 32 })).available, true);
  });
  await exercise("registry", async (ok) => {
    const args = { idempotency_key: "exercise", document: artifact };
    const request = await ok("request_signature", args);
    assert.equal(
      (await ok("get_signature_status", { receipt: request.receipt })).status,
      "awaiting_signature",
    );
    const r = await ok("submit_registration", args);
    assert.deepEqual(
      await ok("get_registration_status", { receipt: r.receipt }),
      r,
    );
  });
} finally {
  rmSync(work, { recursive: true, force: true });
}
