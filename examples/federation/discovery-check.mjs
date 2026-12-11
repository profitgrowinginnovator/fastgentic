// Exercise the signed travel infrastructure with the independent A2A SDK.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { setTimeout as delay } from "node:timers/promises";
import { DefaultAgentCardResolver } from "@a2a-js/sdk/client";
import { openSession, read } from "../travel/runtime.mjs";

const work = mkdtempSync(join(tmpdir(), "fastgentic-discovery-"));
const address = "127.0.0.1:49315";
const origin = "http://" + address;
let site;
try {
  site = await openSession(work, "centre");
  const { token } = read(join(work, "session.json"));
  async function discover(credential, view) {
    const run = site.call("run", view, "api", "a2a", "adapter.a2a@1", {
      listen: address,
    });
    let status;
    const resolver = new DefaultAgentCardResolver({
      fetchImpl: async (input, init) => {
        const url = new URL(input);
        assert.equal(url.href, origin + "/.well-known/agent-card.json");
        const signal = AbortSignal.timeout(90000);
        const headers = new Headers(init?.headers);
        if (credential) headers.set("Authorization", "Bearer " + credential);
        while (!signal.aborted) {
          try {
            const response = await fetch(url, {
              ...init,
              headers,
              redirect: "error",
              signal,
            });
            status = response.status;
            return response;
          } catch (error) {
            if (error.cause?.code !== "ECONNREFUSED") throw error;
            await delay(100, undefined, { signal });
          }
        }
        throw Error("Discovery listener did not become ready");
      },
    });
    const [rpc, peer] = await Promise.allSettled([
      run,
      resolver.resolve(origin),
    ]);
    if (rpc.status === "rejected") throw rpc.reason;
    if (view === "execute") assert.equal(rpc.value.status, "completed");
    else assert.equal(rpc.value, null);
    return { status, peer };
  }
  for (const [credential, view, expected] of [
    [undefined, "execute", 401],
    ["x".repeat(64), "execute", 403],
    [token, "read", 404],
  ]) {
    const { status, peer } = await discover(credential, view);
    assert.equal(status, expected);
    assert.equal(peer.status, "rejected");
    console.log(view, "discovery denied", status);
  }
  const { status, peer } = await discover(token, "execute");
  assert.equal(status, 200);
  if (peer.status === "rejected") throw peer.reason;
  const card = peer.value;
  assert.deepEqual(
    card.skills.map((s) => s.id),
    ["itinerary"],
  );
  assert.equal(card.supportedInterfaces[0].url, origin + "/rpc");
  assert.equal(card.supportedInterfaces[0].protocolBinding, "JSONRPC");
  assert.equal(card.supportedInterfaces[0].protocolVersion, "1.0");
  assert.equal(card.capabilities.streaming, false);
  assert.equal(card.capabilities.pushNotifications, false);
  assert.ok(!JSON.stringify(card).includes(token));
  console.log(
    "Authenticated A2A SDK discovered",
    card.name,
    card.skills[0].id,
    card.version,
  );
} finally {
  try {
    await site?.close();
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
