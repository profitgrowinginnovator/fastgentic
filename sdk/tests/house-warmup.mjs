// Read-only synthetic workspace entry. Do not repeat mutations or resumes on timeout.
import assert from "node:assert/strict";
export async function checkEntry(url, invitation, measure = false) {
  const endpoint = new URL(url);
  assert.equal(endpoint.hostname, "127.0.0.1");
  const post = (route, token) =>
    fetch(new URL(route, endpoint), {
      method: "POST",
      redirect: "error",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
      },
      body: "{}",
      signal: AbortSignal.timeout(285000),
    });
  const start = Date.now();
  for (let attempt = 0; attempt < 2; attempt++) {
    const auth = await post("/local-access-token", invitation);
    assert.equal(auth.status, 200);
    const token = (await auth.json()).access_token;
    const entry = () => post("/invoke/matter_portfolio.entry", token);
    const res = await entry();
    console.log(
      "Entry read",
      attempt + 1,
      res.status,
      Date.now() - start,
      "ms",
    );
    if (res.status === 503 && attempt === 0) {
      await res.text();
      continue;
    }
    assert.equal(res.status, 200);
    assert.equal((await res.json()).status, "completed");
    if (!measure) return;
    const samples = [];
    for (let i = 0; i < 30; i++) {
      const began = performance.now();
      const response = await entry();
      assert.equal(response.status, 200);
      assert.equal((await response.json()).status, "completed");
      samples.push(performance.now() - began);
    }
    return summarizeReads(samples);
  }
}

// Sequential authenticated reads include transport and response decoding.
// Neither token issuance nor model inference is part of the measured interval.
export function summarizeReads(samples) {
  assert(
    samples.length >= 30 && samples.every((x) => Number.isFinite(x) && x > 0),
  );
  const sorted = samples.toSorted((a, b) => a - b);
  const percentile = (p) => sorted[Math.ceil(samples.length * p) - 1];
  const mean = samples.reduce((a, b) => a + b, 0) / samples.length;
  return {
    operation: "matter_portfolio.entry",
    samples_ms: samples,
    p50_ms: percentile(0.5),
    p95_ms: percentile(0.95),
    p99_ms: percentile(0.99),
    variance_ms2:
      samples.reduce((s, x) => s + (x - mean) ** 2, 0) / (samples.length - 1),
    reads_per_second: 1000 / mean,
  };
}
