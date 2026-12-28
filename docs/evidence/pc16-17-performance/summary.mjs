// node summary.mjs <one or more JSONL result files>
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const groups = new Map();
for (const path of process.argv.slice(2)) {
  for (const line of readFileSync(path, "utf8").trim().split("\n")) {
    const row = JSON.parse(line);
    assert.equal(row.warm_ms.length, 30);
    const key = [
      row.os,
      row.app,
      row.version,
      row.installation,
      row.cli_sha256,
      row.browser,
    ].join(",");
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(row);
  }
}
assert(groups.size);
console.log(
  "os,app,version,installation,cli_sha256,browser,metric,n,min,p50,p95,p99,max,population_variance,requests_per_second",
);
for (const [key, rows] of groups) {
  for (const metric of [
    "gateway_ms",
    "screen_ms",
    "first_ms",
    "ready_ms",
    "warm_ms",
    "peak_tree_rss_kib",
    "cache_kib",
  ]) {
    const xs = rows.flatMap((r) => r[metric]).sort((a, b) => a - b);
    assert(xs.every((x) => Number.isFinite(x) && x >= 0));
    const mean = xs.reduce((a, b) => a + b) / xs.length;
    const variance = xs.reduce((s, x) => s + (x - mean) ** 2, 0) / xs.length;
    const percentile = (p) => xs[Math.ceil(p * xs.length) - 1];
    console.log(
      [
        key,
        metric,
        xs.length,
        xs[0],
        percentile(0.5),
        percentile(0.95),
        percentile(0.99),
        xs.at(-1),
        variance.toFixed(3),
        metric === "warm_ms" ? (1000 / mean).toFixed(3) : "",
      ].join(","),
    );
  }
}
