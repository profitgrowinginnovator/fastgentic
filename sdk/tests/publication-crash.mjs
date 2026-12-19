// Test-only. Run with an isolated synthetic project and a crash-probe CLI.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { DatabaseSync } from "node:sqlite";
import { FastgenticClient } from "../packages/client/dist/index.js";

const [binary, root, assets] = process.argv.slice(2).map((p) => resolve(p));
const project = join(root, "project");
const read = (p) => JSON.parse(readFileSync(join(project, p)));
const input = read("publish-request.json");
const invitation = read("test-invitations.json").buyer_conveyancer;
const artifacts = () =>
  readdirSync(join(project, "publications")).filter((p) =>
    p.startsWith("receipt-"),
  );
assert.deepEqual(artifacts(), []);
const gateway = spawn(
  binary,
  [
    "sdk",
    "serve",
    project,
    "--port",
    "0",
    "--token-file",
    join(root, "probe.token"),
    "--principal-digests",
    join(project, "principal-digests.json"),
    "--web-assets",
    assets,
  ],
  {
    stdio: ["ignore", "pipe", "inherit"],
    env: {
      ...process.env,
      FASTGENTIC_TEST_CRASH_STAGE: "after-effect",
      FASTGENTIC_TEST_CRASH_TARGET: "pmd_render",
    },
  },
);
const lines = createInterface({ input: gateway.stdout });
const exited = once(gateway, "exit");
const timeout = setTimeout(() => gateway.kill("SIGKILL"), 360000);
try {
  const [url] = await Promise.race([
    once(lines, "line"),
    exited.then(() => {
      throw Error("startup failed");
    }),
  ]);
  const hit = once(lines, "line");
  const client = new FastgenticClient({
    endpoint: url,
    allowLocalHttp: true,
    getAccessToken: async () => {
      const response = await fetch(url + "/local-access-token", {
        method: "POST",
        headers: {
          Authorization: "Bearer " + invitation,
          "Content-Type": "application/json",
        },
        body: "{}",
      });
      assert.equal(response.status, 200);
      return (await response.json()).access_token;
    },
  });
  let state = await client.invoke({
    application: "matter_portfolio",
    capability: "publish",
    input,
  });
  async function advance() {
    for (let i = 0; i < 8 && state.status === "runnable"; i++)
      state = await client.resume(state.execution, undefined, state.revision);
  }
  await advance();
  assert.equal(state.status, "waiting");
  const presentation = await client.presentation(state.execution);
  assert.equal(presentation.actions[0].label, "Publish document");
  console.log("Signed publication waiting", state.execution);
  writeFileSync(join(root, "execution"), state.execution, { flag: "wx" });
  const drive = async () => {
    state = await client.performPresentationAction(
      state.execution,
      presentation.actions[0].reference,
    );
    await advance();
    throw Error("Probe missed " + state.status);
  };
  const action = drive();
  const [marker] = await Promise.race([hit, action]);
  assert.equal(marker, "CRASH_PROBE after-effect");
  gateway.kill("SIGKILL");
  assert.deepEqual(await exited, [null, "SIGKILL"]);
  await assert.rejects(action);
  assert.equal(artifacts().length, 1);
  const db = new DatabaseSync(join(project, "state/executions.sqlite"), {
    readOnly: true,
  });
  const effect = db
    .prepare(
      "SELECT state,receipt FROM effects WHERE execution=? AND target='pmd_render'",
    )
    .get(state.execution);
  assert.equal(effect.receipt, null);
  console.log("SIGKILL before journal receipt", effect.state);
  db.close();
} finally {
  clearTimeout(timeout);
  if (gateway.exitCode === null && gateway.signalCode === null)
    gateway.kill("SIGKILL");
}
