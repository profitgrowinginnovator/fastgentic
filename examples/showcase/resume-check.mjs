// Launch the documented resume command, probe its owned services and stop it gracefully.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFileSync, existsSync } from "node:fs";
import { resolve, join } from "node:path";
const root = resolve(process.argv[2]),
  before = JSON.parse(readFileSync(join(root, "showcase-session.json")));
const child = spawn(
  process.execPath,
  [
    new URL("./start.mjs", import.meta.url).pathname,
    root,
    "--resume",
    "--without-models",
  ],
  { stdio: ["ignore", "pipe", "inherit"] },
);
const exited = once(child, "exit");
let output = "";
try {
  await new Promise((ok, fail) => {
    const timer = setTimeout(
      () => fail(Error("Resume readiness timeout")),
      180000,
    );
    child.stdout.on("data", (chunk) => {
      output += chunk;
      const urls = new Set(output.match(/http:\/\/127\.0\.0\.1:\d+/g));
      if (output.includes("All isolated workspaces ready") && urls.size === 7) {
        clearTimeout(timer);
        ok();
      }
    });
    child.once("exit", (code) => {
      clearTimeout(timer);
      fail(Error("Early launcher exit " + code));
    });
  });
  const carrier = /Manual message carrier PID (\d+) ready/.exec(output);
  assert.ok(carrier, "Manual carrier did not confirm readiness");
  const urls = [...new Set(output.match(/http:\/\/127\.0\.0\.1:\d+/g))];
  for (const url of urls)
    assert.equal(
      (await fetch(url, { signal: AbortSignal.timeout(5000) })).status,
      200,
    );
  const marker = JSON.parse(readFileSync(join(root, "showcase-session.json")));
  assert.equal(marker.host_sha256, before.host_sha256);
  assert.equal(marker.compiler_sha256, before.compiler_sha256);
  assert.deepEqual(marker.sources, before.sources);
  child.kill("SIGINT");
  const [code] = await exited;
  assert.equal(code, 0);
  assert.ok(output.includes("Manual message carrier stopped cleanly"));
  for (const url of urls)
    await assert.rejects(fetch(url, { signal: AbortSignal.timeout(1000) }));
  assert.equal(existsSync(join(root, "inspection/operator.token")), false);
  assert.throws(() => process.kill(Number(carrier[1]), 0), { code: "ESRCH" });
  console.log(
    JSON.stringify({
      result: "passed",
      ready_ms: marker.last_ready_ms,
      healthy_services: 7,
      approved_message_carrier_ready_and_stopped: true,
      original_host_and_sources: true,
      all_listeners_closed: true,
      private_state_retained: true,
    }),
  );
} finally {
  if (child.exitCode === null && child.signalCode === null) {
    child.kill("SIGINT");
    await exited;
  }
}
