// Bounded local measurement against the real signed read-only provider, not a scale claim.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { readFileSync } from "node:fs";
import { serveExplorer } from "./adapter.mjs";
const root = resolve(process.argv[2]);
const count = 12,
  concurrency = 1,
  timings = [];
const service = await serveExplorer({
  sources: [
    {
      id: "invoice",
      label: "Invoice",
      deployment: join(root, "invoice-observer/deployment.json"),
      identity: "operator",
      route: "history",
    },
  ],
  web: join(root, "web"),
  tokenFile: join(root, "load-operator.token"),
});
try {
  const token = readFileSync(join(root, "load-operator.token"), "utf8").trim();
  if (process.argv.includes("--admission")) {
    const invoke = async () => {
      const response = await fetch(service.url + "/graph", {
        method: "POST",
        headers: {
          authorization: "Bearer " + token,
          "content-type": "application/json",
        },
        body: JSON.stringify({ source: "invoice", after: null }),
        signal: AbortSignal.timeout(120000),
      });
      await response.arrayBuffer();
      return response.status;
    };
    assert.deepEqual(
      (await Promise.all([invoke(), invoke()])).sort(),
      [200, 429],
    );
    console.log(
      JSON.stringify({
        result: "passed",
        concurrent_reads: 2,
        admitted: 1,
        explicitly_throttled: 1,
      }),
    );
  } else {
    let next = 0;
    await Promise.all(
      Array.from({ length: concurrency }, async () => {
        while (next++ < count) {
          const start = performance.now();
          const response = await fetch(service.url + "/graph", {
            method: "POST",
            headers: {
              authorization: "Bearer " + token,
              "content-type": "application/json",
            },
            body: JSON.stringify({ source: "invoice", after: null }),
            signal: AbortSignal.timeout(120000),
          });
          assert.equal(response.status, 200);
          const result = await response.json();
          assert.ok(Array.isArray(result.nodes));
          timings.push(performance.now() - start);
        }
      }),
    );
    timings.sort((a, b) => a - b);
    const percentile = (p) =>
      Math.round(timings[Math.ceil(p * timings.length) - 1] * 100) / 100;
    console.log(
      JSON.stringify({
        result: "passed",
        scope:
          "local signed invoice observer; graph HTTP round trip including native process",
        samples: timings.length,
        concurrency,
        p50_ms: percentile(0.5),
        p95_ms: percentile(0.95),
        durable_writes: 0,
        model_cost: "Unavailable",
        scale_claim: false,
      }),
    );
  }
} finally {
  await service.close();
}
