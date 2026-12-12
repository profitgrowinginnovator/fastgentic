// Run with Node 24 and the public CLI containing the buyerfunding template.
import assert from "node:assert/strict";
import { execFile, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { promisify } from "node:util";

const run = promisify(execFile);
const work = await mkdtemp(join(tmpdir(), "fg-buyer-funding-"));
const cwd = join(work, "case");
const cli = async (...args) =>
  JSON.parse((await run("fastgentic", args, { cwd, timeout: 180000 })).stdout);
const read = async (file) =>
  JSON.parse(await readFile(join(cwd, file), "utf8"));
async function serve(action) {
  const child = spawn(
    "fastgentic",
    ["run", "application.wasm", "--profile", "local"],
    { cwd, stdio: ["ignore", "pipe", "inherit"] },
  );
  const end = once(child, "exit");
  try {
    await Promise.race([
      once(child.stdout, "data", { signal: AbortSignal.timeout(180000) }),
      end.then(([code]) => {
        throw Error("Server exited: " + code);
      }),
    ]);
    await action();
  } finally {
    if (child.exitCode === null && child.signalCode === null) {
      child.kill("SIGTERM");
      const timer = setTimeout(() => child.kill("SIGKILL"), 10000);
      try {
        await end;
      } finally {
        clearTimeout(timer);
      }
    }
  }
}
const case_id = "FG-CONV-001";
async function invoke(capability, input) {
  await writeFile(join(cwd, "request.json"), JSON.stringify(input));
  let result = await cli(
    "invoke",
    "buyerfunding." + capability,
    "--input",
    "request.json",
  );
  for (let i = 0; i < 16 && result.status === "runnable"; i++)
    result = await cli("resume", result.execution);
  console.log(capability, result.execution, result.status);
  return result;
}
const original = { case_id, revision: 1 };
const revised = { case_id, revision: 2 };
const proposal = { ...original, price_pence: 61500000 };
async function completed(capability, input) {
  const result = await invoke(capability, input);
  assert.equal(result.status, "completed", JSON.stringify(result));
  return JSON.parse(result.output_json);
}
try {
  await run("fastgentic", ["init", cwd, "--example", "buyerfunding"], {
    timeout: 30000,
  });
  const build = await cli(
    "build",
    "application.json",
    "-o",
    "application.wasm",
  );
  await cli("export", "application.wasm", "-o", "exported.json");
  const authored = await read("application.json");
  const canonical = await read("exported.json");
  for (const [name, cap] of Object.entries(authored.capabilities)) {
    assert.deepEqual(canonical.capabilities[name].config, cap.config);
  }
  assert.equal(
    (await cli("build", "exported.json", "-o", "rebuilt.wasm")).sha256,
    build.sha256,
  );
  await cli("export", "rebuilt.wasm", "-o", "roundtrip.json");
  assert.deepEqual(
    await readFile(join(cwd, "exported.json")),
    await readFile(join(cwd, "roundtrip.json")),
  );
  console.log("Signed application", build.sha256);
  await serve(async () => {
    const first = await completed("settlement_calculate", original);
    assert.deepEqual(first, {
      ...original,
      price_pence: 62500000,
      status: "accepted",
      confirmed_pence: 62500000,
      balance_pence: 0,
      funding_status: "balanced",
    });
    for (const finding of [
      "missing_certificate",
      "covenant_consent",
      "gifted_deposit",
    ]) {
      const row = await completed("review_requirement", {
        ...original,
        finding,
      });
      assert.equal(row.finding, finding);
      assert.equal(row.disposition, "requires_review");
      assert.equal(row.version, 1);
      assert.match(row.digest, /^[a-f0-9]{64}$/);
    }
    const saved = await completed("offer_propose_revision", proposal);
    assert.deepEqual(saved, {
      ...revised,
      price_pence: 61500000,
      status: "proposed",
    });
    assert.deepEqual(
      await completed("offer_propose_revision", proposal),
      saved,
    );
    for (const bad of [
      { ...proposal, price_pence: 61000000 },
      { ...proposal, revision: 2 },
      { ...proposal, case_id: "FG-CONV-002" },
    ]) {
      await assert.rejects(invoke("offer_propose_revision", bad), {
        code: 1,
        stderr: /execution "failed": "conflict"/,
      });
    }
  });
  await serve(async () => {
    const next = await completed("settlement_calculate", revised);
    assert.deepEqual(next, {
      ...revised,
      status: "proposed",
      price_pence: 61500000,
      confirmed_pence: 0,
      balance_pence: 61500000,
      funding_status: "requires_confirmation",
    });
    assert.equal(
      (await completed("settlement_calculate", original)).status,
      "accepted",
    );
  });
  const db = new DatabaseSync(
    join(cwd, ".fastgentic/state-sql/business.sqlite"),
    { readOnly: true },
  );
  try {
    assert.equal(db.prepare("SELECT count(*) AS n FROM offer").get().n, 2);
    assert.equal(
      db.prepare("SELECT count(*) AS n FROM funding_evidence").get().n,
      3,
    );
  } finally {
    db.close();
  }
  console.log(
    "Verified proposal replay, conflicting and stale writes, restart and independent database counts.",
  );
} finally {
  await rm(work, { recursive: true, force: true });
}
