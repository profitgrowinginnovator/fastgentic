import { checkEntry } from "./house-warmup.mjs";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { FastgenticClient } from "../packages/client/dist/index.js";

const [root, cli, web] = process.argv.slice(2);
const project = join(root, "project");
const tokenFile = join(root, "cutover-" + process.pid + ".token");
const invitation = JSON.parse(
  await readFile(join(project, "test-invitations.json"), "utf8"),
).buyer_conveyancer;
let gateway;
async function start() {
  gateway = spawn(
    cli,
    [
      "sdk",
      "serve",
      project,
      "--port",
      "0",
      "--token-file",
      tokenFile,
      "--principal-digests",
      join(project, "principal-digests.json"),
      "--web-assets",
      web,
    ],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const [url] = await Promise.race([
    once(createInterface({ input: gateway.stdout }), "line"),
    once(gateway, "exit").then(([code]) => {
      throw Error("Gateway exited " + code);
    }),
  ]);
  const post = (route, token, input) =>
    fetch(url + route, {
      method: "POST",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(input),
      signal: AbortSignal.timeout(285000),
    });
  async function authenticate() {
    const result = await post("/local-access-token", invitation, {});
    assert.equal(result.status, 200);
    const lastToken = (await result.json()).access_token;
    return lastToken;
  }
  await checkEntry(url, invitation);
  const client = new FastgenticClient({
    endpoint: url,
    allowLocalHttp: true,
    getAccessToken: authenticate,
  });
  return { client, url };
}

async function advance(client, state) {
  for (let step = 0; state.status === "runnable" && step < 8; step++) {
    state = await client.resume(state.execution, undefined, state.revision);
  }
  return state;
}
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const index = JSON.parse(await readFile(join(root, "candidate-index.json")));
const base = sha(await readFile(join(root, "portfolio.wasm")));
const candidate = index.routes.detail.active;
async function activate() {
  const child = spawn(
    cli,
    [
      "activate-applications",
      join(project, "cutover-deployment.json"),
      join(root, "candidate-index.json"),
      "--expected-revision",
      "1",
    ],
    { stdio: "inherit" },
  );
  const [code] = await once(child, "exit");
  assert.equal(code, 0);
}
async function review(client) {
  return advance(
    client,
    await client.invoke({
      application: "matter_portfolio",
      capability: "review",
      input: { case_id: "CASE-01", document_id: "sale-contract", revision: 2 },
    }),
  );
}
async function detail(client) {
  const run = await client.invoke({
    application: "matter_portfolio",
    capability: "detail",
    input: { case_id: "CASE-01" },
  });
  return client.presentation(run.execution);
}
async function frontend(url) {
  const response = await fetch(url + "/app.js");
  assert.equal(response.status, 200);
  return sha(Buffer.from(await response.arrayBuffer()));
}
try {
  const { client, url } = await start();
  const first = await detail(client);
  assert.equal(first.applicationDigest, base);
  assert.match(JSON.stringify(first.spec), /Case overview/);
  const pending = await review(client);
  assert.equal(pending.status, "waiting");
  const original = await client.presentation(pending.execution);
  assert.equal(original.actions[0].label, "Record document review");
  const hash = await frontend(url);
  console.log("Baseline waiting review and frontend hash verified");
  await activate();
  console.log("Operator approval committed");
  const next = await detail(client);
  assert.equal(next.applicationDigest, candidate);
  const input = JSON.parse(
    await readFile(join(project, "publish-request.json")),
  );
  const current = await advance(
    client,
    await client.invoke({
      application: "matter_portfolio",
      capability: "publish",
      input,
    }),
  );
  assert.equal(current.status, "waiting");
  const updated = await client.presentation(current.execution);
  assert.equal(updated.applicationDigest, candidate);
  assert.equal(updated.actions[0].label, "Publish document");
  assert.match(JSON.stringify(updated.spec), /RecordDetail/);
  assert.match(JSON.stringify(updated.spec), /Published revision/);
  const prior = await client.presentation(pending.execution);
  assert.equal(prior.applicationDigest, base);
  assert.equal(prior.actions[0].label, original.actions[0].label);
  assert.equal(await frontend(url), hash);
  const completed = await advance(
    client,
    await client.performPresentationAction(
      pending.execution,
      prior.actions[0].reference,
    ),
  );
  assert.equal(completed.status, "completed");
  const published = await advance(
    client,
    await client.performPresentationAction(
      current.execution,
      updated.actions[0].reference,
    ),
  );
  assert.equal(published.status, "completed", JSON.stringify(published));
  console.log(
    "JSON-only upgrade introduced publication approval and a receipt component; both versions completed on their pinned digests.",
    JSON.stringify({ base, candidate, hash }),
  );
} finally {
  if (gateway?.exitCode === null && gateway.signalCode === null) gateway.kill();
}
