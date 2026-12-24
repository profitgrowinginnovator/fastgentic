// Serve with the public SDK gateway using the releases signed by fastgentic build.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { FastgenticClient } from "@fastgentic/client";
import { spawn } from "node:child_process";
import { once } from "node:events";
import assert from "node:assert/strict";

const [source, destination] = process.argv.slice(2);
if (!source || !destination)
  throw Error("Supply the built invoice project and a new workspace directory");
const project = resolve(source),
  work = resolve(destination);
const load = (name) => JSON.parse(readFileSync(join(project, name), "utf8"));
const approval = load("application.routes.json").validate;
const policy = JSON.parse(approval.manifest);
if (
  policy.capability !== "validate" ||
  policy.contract !== "invoice.validate@1" ||
  policy.max_grants.length !== 0
)
  throw Error(
    "Build the standard invoice application before preparing its approval workspace",
  );
const store = JSON.parse(load("infrastructure.release.json").manifest);
if (
  store.contract !== "local.execution-store@1" ||
  store.tenant !== policy.tenant
)
  throw Error(
    "Build the matching local infrastructure before preparing its approval workspace",
  );
process.umask(0o077);
mkdirSync(work, { mode: 0o700 });
const save = (name, value) =>
  writeFileSync(join(work, name), JSON.stringify(value), {
    flag: "wx",
    mode: 0o600,
  });
mkdirSync(join(work, "state"));
save("validate.release.json", approval);
save("deployment.json", {
  trust_roots: load(".fastgentic/trust.json"),
  identities: {
    reviewer: {
      tenant: policy.tenant,
      actor: "invoice-reviewer",
      scopes: ["invoke:validate"],
    },
    store: {
      tenant: policy.tenant,
      actor: "store",
      scopes: ["invoke:execution-store", "execution-store.manage", "fs:state"],
    },
  },
  routes: {
    validate: {
      component: join(project, "application.wasm"),
      release: join(work, "validate.release.json"),
    },
    "execution-store": {
      component: join(project, "infrastructure.wasm"),
      release: join(project, "infrastructure.release.json"),
      infrastructure: true,
      files: [
        {
          scope: "fs:state",
          path: join(work, "state"),
          guest_path: "/data",
          read_only: false,
        },
      ],
    },
  },
  execution_store: {
    identity: "store",
    route: "execution-store",
    contract: store.contract,
    policy_ref: "local",
  },
  execution_limits: { deadline_ms: 60000, fuel: 200000000, dispatch_depth: 4 },
});
save("profile.json", {
  actor: "reviewer",
  workspace_deployment: "deployment.json",
  public: { "invoice.validate": ["validate", policy.contract] },
  components: ["TaskActions@1", "ExecutionStatus@1"],
});

// Test-only compatibility client. The signed validator owns both outcomes.
const token = join(work, "operator.token");
const server = spawn(
  process.env.FASTGENTIC_TEST_CLI || "fastgentic",
  ["sdk", "serve", work, "--port", "0", "--token-file", token],
  { stdio: ["ignore", "pipe", "inherit"] },
);
const exited = once(server, "exit");
try {
  const url = await Promise.race([
    once(server.stdout, "data", { signal: AbortSignal.timeout(120000) }).then(
      ([data]) => data.toString().trim(),
    ),
    exited.then(() => {
      throw Error("Gateway exited before readiness");
    }),
  ]);
  const endpoint = new URL(url);
  assert.equal(endpoint.hostname, "127.0.0.1");
  const denied = await fetch(new URL("/session", endpoint), {
    method: "POST",
    headers: {
      Authorization: "Bearer wrong",
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ protocol: 1, components: [] }),
    signal: AbortSignal.timeout(15000),
  });
  assert.equal(denied.status, 401);
  const client = new FastgenticClient({
    endpoint: url,
    allowLocalHttp: true,
    getAccessToken: async () => readFileSync(token, "utf8").trim(),
  });
  const executions = new Set();
  for (const approved of [false, true]) {
    const signal = AbortSignal.timeout(180000);
    let result = await client.invoke(
      { application: "invoice", capability: "validate", input: { approved } },
      signal,
    );
    for (let step = 0; result.status === "runnable" && step < 4; step++) {
      result = await client.resume(result.execution, signal, result.revision);
    }
    assert.equal(result.status, approved ? "completed" : "failed");
    executions.add(result.execution);
    console.log(
      JSON.stringify({
        approved,
        status: result.status,
        revision: result.revision,
      }),
    );
  }
  assert.equal(executions.size, 2);
} finally {
  server.kill("SIGTERM");
  await exited;
}
