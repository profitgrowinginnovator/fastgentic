// Qualify the A2A task projection of the same signed handoff used by the native fixture.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import {
  createHash,
  generateKeyPairSync,
  randomBytes,
  sign,
} from "node:crypto";
import { once } from "node:events";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createServer } from "node:net";
import { setTimeout as delay } from "node:timers/promises";
import { SendMessageRequest, Task, TaskState } from "@a2a-js/sdk";
import { JsonRpcTransportFactory } from "@a2a-js/sdk/client";

import { FastgenticClient } from "../../sdk/packages/client/dist/index.js";

const [application, adapter, sqlite] = process.argv.slice(2);
if (!sqlite)
  throw new Error(
    "Supply the signed-catalogue application, local adapter and history-enabled SQLite guest",
  );
const work = mkdtempSync(join(tmpdir(), "fastgentic-handoff-task-"));
const workspace = join(work, "workspace");
const compiler =
  process.env.FASTGENTIC_COMPILER ?? "target/debug/fastgentic-compiler";
const host = process.env.FASTGENTIC_HOST ?? "target/debug/fastgentic-host";
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const run = (executable, args) =>
  execFileSync(executable, args, { stdio: "inherit" });
const write = (name, value) => {
  const path = join(work, name);
  writeFileSync(path, JSON.stringify(value), { mode: 0o600 });
  return path;
};
const key = generateKeyPairSync("ed25519");
const expiry = Date.now() + 3_600_000;
const protocol = { serviceParameters: { "A2A-Version": "1.0" } };
const reserve = createServer().listen(0, "127.0.0.1");
await once(reserve, "listening");
const address = "127.0.0.1:" + reserve.address().port;
await new Promise((success, failure) =>
  reserve.close((error) => (error ? failure(error) : success())),
);
const endpoint = "http://" + address + "/rpc";
const tenant = "native-fixture";
const token = randomBytes(32).toString("hex");
const scopes = [
  "tcp:listen:" + address,
  "http:token-sha256:" + sha(token),
  "delegate:incident",
];
const active = new Set();
try {
  run(process.execPath, [
    "scripts/pr14/hosted/signed-catalogue.mjs",
    workspace,
    application,
    sqlite,
  ]);
  const base = JSON.parse(
    readFileSync(join(workspace, "deployment.json"), "utf8"),
  );
  const definition = write("adapter.json", {
    schema_version: "1",
    profile: "local",
    adapters: ["a2a@1"],
    providers: {},
    bindings: {
      a2a: {
        target: "incident",
        contract: "service.incident@1",
        input_field: "ticket",
        task_grants: [],
        task_lookup: { parent_route: "a2a", input_subscriptions: ["approval"] },
      },
    },
  });
  const wat = join(work, "adapter.wat"),
    data = join(work, "data.wasm"),
    component = join(work, "adapter.wasm");
  run(compiler, ["embed-definition", definition, wat]);
  run(process.env.WASM_TOOLS ?? "wasm-tools", ["parse", wat, "-o", data]);
  run(process.env.WAC ?? "wac", [
    "compose",
    "examples/infrastructure/local.wac",
    "--dep",
    "fastgentic:data=" + data,
    "--dep",
    "fastgentic:local=" + resolve(adapter),
    "--dep",
    "fastgentic:sqlite=" + resolve(sqlite),
    "-o",
    component,
  ]);
  const digest = sha(readFileSync(component));
  const executionStore = base.execution_stores[tenant];
  delete base.execution_stores;
  base.trust_roots.a2a = {
    public_key: key.publicKey
      .export({ type: "spki", format: "der" })
      .subarray(-32)
      .toString("hex"),
    valid_until_unix_ms: expiry,
    revoked: false,
  };
  function profile(name, operations, mount, managed = false) {
    const grants = [...scopes, ...operations, ...(mount ? [mount] : [])];
    const manifest = JSON.stringify({
      schema: 1,
      abi: "fastgentic:runtime/application@0.1.0",
      tenant,
      capability: "a2a",
      contract: "adapter.a2a@1",
      sha256: digest,
      max_grants: grants,
      valid_until_unix_ms: expiry,
    });
    const release = write(name + ".release.json", {
      key_id: "a2a",
      manifest,
      signature: sign(null, Buffer.from(manifest), key.privateKey).toString(
        "hex",
      ),
    });
    return write(name + ".json", {
      ...base,
      execution_store: managed ? executionStore : undefined,
      identities: {
        ...base.identities,
        peer: { actor: "reviewer", tenant, scopes: ["invoke:a2a", ...grants] },
      },
      routes: {
        ...(managed ? base.routes : {}),
        a2a: {
          component,
          release,
          infrastructure: true,
          files: mount
            ? [
                {
                  scope: mount,
                  path: join(workspace, "data"),
                  guest_path: "/data",
                  read_only: mount === "fs:history",
                },
              ]
            : [],
        },
      },
    });
  }
  const submit = profile("submit", ["invoke:incident"], undefined, true);
  const inspect = profile("inspect", ["execution:observe-own"], "fs:history");
  const control = profile(
    "control",
    ["control-children:a2a", "cancel:incident"],
    "fs:task-control",
  );
  const activation = write("listen.json", { listen: address });
  async function request(config, operation) {
    const processHandle = spawn(
      host,
      ["run", config, "peer", "a2a", "adapter.a2a@1", activation],
      {
        stdio: ["ignore", "ignore", "inherit"],
        env: { ...process.env, RAYON_NUM_THREADS: "2" },
      },
    );
    active.add(processHandle);
    const done = once(processHandle, "exit");
    processHandle.once("exit", () => active.delete(processHandle));
    const failed = new AbortController();
    processHandle.once("exit", (code) => {
      if (code !== 0) failed.abort();
    });
    const signal = AbortSignal.any([
      AbortSignal.timeout(180000),
      failed.signal,
    ]);
    const factory = new JsonRpcTransportFactory({
      fetchImpl: async (url, init) => {
        assert.equal(String(url), endpoint);
        const headers = new Headers(init.headers);
        headers.set("Authorization", "Bearer " + token);
        for (;;) {
          try {
            return await fetch(url, {
              ...init,
              headers,
              redirect: "error",
              signal,
            });
          } catch (error) {
            if (error.cause?.code !== "ECONNREFUSED" || signal.aborted)
              throw error;
            await delay(100, undefined, { signal });
          }
        }
      },
    });
    const client = await factory.create(endpoint, {
      supportedInterfaces: [
        { url: endpoint, protocolBinding: "JSONRPC", protocolVersion: "1.0" },
      ],
    });
    try {
      return await operation(client);
    } finally {
      if (processHandle.exitCode === null && signal.aborted)
        processHandle.kill();
      const [code, exitSignal] = await done;
      if (!signal.aborted)
        assert.equal(code, 0, exitSignal ?? "Listener failed");
    }
  }
  async function submitHandoff(messageId) {
    const task = await request(submit, (client) =>
      client.sendMessage(
        SendMessageRequest.fromJSON({
          message: {
            messageId,
            role: "ROLE_USER",
            parts: [{ text: "A2A handoff" }],
          },
          configuration: { returnImmediately: true },
        }),
        protocol,
      ),
    );
    assert.equal(task.status.state, TaskState.TASK_STATE_SUBMITTED);
    assert.ok(task.id && task.contextId && task.id !== task.contextId);
    const waiting = JSON.parse(
      execFileSync(host, ["resume", submit, "peer", task.id], {
        encoding: "utf8",
      }),
    );
    assert.equal(waiting.status, "waiting");
    return task;
  }

  const task = await submitHandoff("handoff-cancel");
  const waiting = await request(inspect, (client) =>
    client.getTask({ id: task.id }, protocol),
  );
  assert.equal(waiting.status.state, TaskState.TASK_STATE_INPUT_REQUIRED);
  assert.equal(waiting.contextId, task.contextId);
  await assert.rejects(
    request(inspect, (client) => client.cancelTask({ id: task.id }, protocol)),
    (error) => error.envelopeCode === -32001,
  );
  const cancelled = await request(control, (client) =>
    client.cancelTask({ id: task.id }, protocol),
  );
  assert.equal(cancelled.status.state, TaskState.TASK_STATE_CANCELED);
  const after = await request(inspect, (client) =>
    client.getTask({ id: task.id }, protocol),
  );
  assert.equal(after.status.state, TaskState.TASK_STATE_CANCELED);
  assert.equal(after.contextId, task.contextId);
  console.log(
    "Fresh A2A listeners recovered the signed handoff task and enforced scoped durable cancellation.",
  );
  const second = await submitHandoff("handoff-complete");
  const sdkToken = join(workspace, "token");
  const gateway = spawn(
    process.env.FASTGENTIC_CLI ?? "target/debug/fastgentic",
    ["sdk", "serve", workspace, "--port", "0", "--token-file", sdkToken],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  active.add(gateway);
  const stopped = once(gateway, "exit");
  gateway.once("exit", () => active.delete(gateway));
  try {
    const [url] = await Promise.race([
      once(gateway.stdout, "data", { signal: AbortSignal.timeout(20000) }),
      stopped.then(([code]) => {
        throw Error("SDK gateway exited " + code);
      }),
    ]);
    const sdk = new FastgenticClient({
      endpoint: String(url).trim(),
      allowLocalHttp: true,
      getAccessToken: async () => readFileSync(sdkToken, "utf8").trim(),
    });
    const { actions } = await sdk.presentationActions(second.id);
    const action = actions.find(({ id }) => id === "acknowledge");
    assert.ok(action);
    const runnable = await sdk.performPresentationAction(
      second.id,
      action.reference,
    );
    const completed = await sdk.resume(second.id, undefined, runnable.revision);
    assert.equal(completed.status, "completed");
    assert.equal(JSON.parse(completed.output_json).decision, "approve");
  } finally {
    gateway.kill("SIGINT");
    await stopped;
  }
  const receipt = await request(inspect, (client) =>
    client.getTask({ id: second.id }, protocol),
  );
  assert.equal(receipt.status.state, TaskState.TASK_STATE_COMPLETED);
  assert.equal(receipt.contextId, second.contextId);
  assert.equal(
    JSON.parse(Task.toJSON(receipt).artifacts[0].parts[0].text).decision,
    "approve",
  );
  console.log(
    "A new A2A connection read the same durable handoff completed by a signed SDK action.",
  );
} finally {
  for (const child of active) child.kill();
  rmSync(work, { force: true, recursive: true });
}
