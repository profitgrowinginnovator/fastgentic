// Test-only measurement of a local CLI process using the existing PR-02 fixture.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
const host = "target/harness/debug/fastgentic-host";
const deployment = "target/pc00/host/deployment.json";
const input = "target/pc00/echo/input.json";
const hash = (path) =>
  createHash("sha256").update(readFileSync(path)).digest("hex");
const samples = [];
for (let i = 0; i < 5; i++) {
  const cache = mkdtempSync(join(tmpdir(), "pc00-host-"));
  try {
    const start = process.hrtime.bigint();
    const child = spawnSync(
      host,
      ["run", deployment, "local-test", "echo", "example.echo@1", input],
      {
        env: { ...process.env, XDG_CACHE_HOME: cache },
        encoding: "utf8",
        timeout: 90000,
      },
    );
    const ns = Number(process.hrtime.bigint() - start);
    assert.equal(child.status, 0, child.stderr);
    assert.deepEqual(JSON.parse(child.stdout), { value: 42 });
    samples.push(ns);
  } finally {
    rmSync(cache, { recursive: true });
  }
}
console.log(
  JSON.stringify(
    {
      host_sha256: hash(host),
      host_bytes: readFileSync(host).length,
      component_sha256: hash("target/pc00/host/fixture.wasm"),
      observations_ns: samples,
      p95_ns: Math.max(...samples),
    },
    null,
    2,
  ),
);
