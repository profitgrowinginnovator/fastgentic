import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { inspectEffects } from "@fastgentic/client";
import { FastgenticExecutionDetail } from "@fastgentic/react";
const row = (id) => ({
  id,
  target: "records",
  state: "receipt",
  fields: { secret: "private-value" },
});
const page = (effects, more = false, revision = 3) => ({
  effects,
  more,
  revision,
});
const signal = () => new AbortController().signal;
test("invoice and network share bounded redacted inspection", async () => {
  for (const execution of ["invoice-1", "network-1"]) {
    const calls = [];
    const value = await inspectEffects(
      async (q) => {
        calls.push(q);
        return q.after ? page([row("b")]) : page([row("a")], true);
      },
      execution,
      signal(),
    );
    assert.equal(calls[1].after, "a");
    const html = renderToStaticMarkup(
      React.createElement(FastgenticExecutionDetail, {
        spec: { component: "ExecutionDetail@1", title: execution },
        value,
      }),
    );
    assert.match(html, /Recorded effects/);
    assert.match(html, /unavailable/);
    assert.doesNotMatch(JSON.stringify(value) + html, /private-value/);
  }
});
test("drift, repeated cursors, malformed pages and exhausted budgets fail", async () => {
  for (const next of [
    page([row("b")], false, 4),
    page([row("a")]),
    page([], true),
    page([row("b")], true),
  ]) {
    let calls = 0;
    await assert.rejects(
      inspectEffects(
        async () => (++calls === 1 ? page([row("a")], true) : next),
        "invoice",
        signal(),
        2,
      ),
    );
  }
  for (const invalid of [
    null,
    page(Array.from({ length: 33 }, (_, i) => row(String(i)))),
    { ...page([]), revision: -1 },
  ])
    await assert.rejects(
      inspectEffects(async () => invalid, "invoice", signal()),
    );
});
test("cancellation and denial stop without retries", async () => {
  const controller = new AbortController();
  controller.abort();
  await assert.rejects(
    inspectEffects(
      async () => assert.fail("read after abort"),
      "invoice",
      controller.signal,
    ),
  );
  let calls = 0;
  const denial = Object.assign(new Error("Denied"), { status: 403 });
  await assert.rejects(
    inspectEffects(
      async () => {
        calls++;
        throw denial;
      },
      "invoice",
      signal(),
    ),
    (e) => e === denial,
  );
  assert.equal(calls, 1);
});
test("view rejects privileged fields and escapes labels", () => {
  const show = (value) =>
    renderToStaticMarkup(
      React.createElement(FastgenticExecutionDetail, {
        spec: { component: "ExecutionDetail@1", title: "Inspection" },
        value,
      }),
    );
  assert.match(
    show({ execution: "invoice", revision: 3, effects: [row("a")] }),
    /Invalid execution/,
  );
  assert.match(
    show({ execution: "<script>", revision: 3, effects: [] }),
    /&lt;script&gt;/,
  );
});

test("authenticated client renews credentials per page and sends fixed read-only requests", async () => {
  const { FastgenticClient } = await import("@fastgentic/client");
  let tokens = 0;
  const calls = [];
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => `token-${++tokens}`,
    fetch: async (url, init) => {
      assert.equal(url.pathname, "/effects");
      assert.equal(init.credentials, "omit");
      assert.equal(init.redirect, "error");
      calls.push(JSON.parse(init.body));
      assert.equal(init.headers.Authorization, `Bearer token-${calls.length}`);
      return Response.json(
        page([row(calls.length === 1 ? "a" : "b")], calls.length === 1),
      );
    },
  });
  const value = await client.inspectEffects("invoice-1");
  assert.deepEqual(calls, [
    { execution: "invoice-1", after: null },
    { execution: "invoice-1", after: "a" },
  ]);
  assert.equal(value.effects.length, 2);
  assert.equal(tokens, 2);
  await assert.rejects(client.inspectEffects("../other"));
  assert.equal(calls.length, 2);
});

test("client inspection preserves HTTP denial and cancels before transport", async () => {
  const { FastgenticClient } = await import("@fastgentic/client");
  let calls = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "token",
    fetch: async () => {
      calls++;
      return Response.json({}, { status: 404 });
    },
  });
  await assert.rejects(
    client.inspectEffects("invoice"),
    (e) => e.status === 404,
  );
  assert.equal(calls, 1);
  await assert.rejects(client.inspectEffects("invoice", AbortSignal.abort()));
  assert.equal(calls, 1);
});
