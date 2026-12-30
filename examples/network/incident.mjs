import { services } from "../services.mjs";
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdirSync } from "node:fs";
import { packageFixture, provisionRecordFixture } from "../record-fixture.mjs";
import { join, resolve } from "node:path";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";
import {
  read,
  write,
  native,
  root,
  assets,
  release,
  supplierReady,
} from "../travel/runtime.mjs";
import { models } from "../models.mjs";
if (process.argv.length !== 3)
  throw new Error("Usage: node examples/network/incident.mjs NEW_PROJECT");
process.umask(0o077);
const project = resolve(process.argv[2]),
  out = join(assets, "network-records"),
  app = join(out, "application/application.wasm"),
  infra = join(out, "infrastructure.wasm");
const caps = read(join(out, "application/definition.json")).capabilities;
const cache = join(assets, "pr-07/embedding-models");
await models(["gemma3/latest", "all-minilm/22m"], cache);
const host = join(release(), "fastgentic-host");
execFileSync("fastgentic", ["init", project], { timeout: 30000 });
const work = join(project, ".fastgentic/fixture");
mkdirSync(work);
for (const name of ["state", "index", "peer"]) mkdirSync(join(work, name));
const plan = read(join(root, "examples/record-templates.json")).devices.example
  .local_plan;
assert.deepEqual(
  caps.topology.config,
  read(join(root, "examples/network/topology.json")).config,
);
const bearer = randomBytes(32).toString("hex");
write(join(work, "peer/connection.json"), {
  address: "127.0.0.1:49313",
  bearer,
});
write(join(work, "calendar.json"), { role: "calendar", port: 49313, bearer });
const rag = caps.playbooks.permissions,
  manage = ["fs:state", "execution-store.manage"];
const scopes = {
  noc: ["invoke:incident", "cancel:incident", ...caps.incident.permissions],
  indexer: ["invoke:policy-index", ...rag, "index:write"],
  store: ["invoke:state", ...manage],
  "field-tech": ["deliver:field-edge-a"],
  visitor: ["invoke:incident"],
};
const identities = Object.fromEntries(
  Object.entries(scopes).map(([actor, scopes]) => [
    actor,
    { tenant: "synthetic", actor, scopes: [...new Set(scopes)] },
  ]),
);
const mount = (s, name, guest_path, read_only = true) => ({
  scope: s,
  path: join(work, name),
  guest_path,
  read_only,
});
const binding = (capability, contract, max_grants, files = []) => ({
  capability,
  contract,
  max_grants,
  files,
});
const serviceBindings = {
  state: binding("execution-store", "local.execution-store@1", manage, [
    mount("fs:state", "state", "/data", false),
  ]),
  sql: await provisionRecordFixture({
    project,
    data: join(work, "sql"),
    infrastructure: infra,
    owner: identities.noc,
    capability: caps.topology,
    plan,
  }),
  "policy-index": binding(
    "policy-index",
    "local.policy-index@1",
    [...rag, "index:write"],
    [mount("fs:policy-index", "index", "/data", false)],
  ),
  model: binding("model", "local.model@1", [
    "model:assess",
    "tcp:connect:127.0.0.1:49312",
  ]),
  "mcp-client": binding(
    "mcp-client",
    "local.mcp-client@1",
    [
      "fs:mcp-client",
      "mcp:tool:maintenance_window",
      "tcp:connect:127.0.0.1:49313",
    ],
    [mount("fs:mcp-client", "peer", "/peer")],
  ),
};
const routes = {};
let trust_roots;
for (const [name, component, bindings] of [
  ["infra", infra, serviceBindings],
  [
    "app",
    app,
    Object.fromEntries(
      Object.entries(caps).map(([k, v]) => [
        k,
        binding(k, "network." + k + "@1", v.permissions),
      ]),
    ),
  ],
]) {
  const folder = join(work, name);
  const cfg = await packageFixture({
    directory: work,
    project,
    name,
    component,
    identities,
    routes: bindings,
    tenant: "synthetic",
    keyId: "development",
  });
  trust_roots = cfg.trust_roots;
  for (const [k, r] of Object.entries(cfg.routes))
    routes[k] = {
      ...r,
      component: join(folder, r.component),
      release: join(folder, r.release),
      infrastructure: name === "infra",
    };
}
const base = {
  identities,
  trust_roots,
  execution_limits: { deadline_ms: 120000, fuel: 600000000, dispatch_depth: 8 },
  resource_policy: read(
    join(root, "examples/infrastructure/resource-policy.json"),
  ),
};
assert.deepEqual(routes.sql.files.map((file) => file.guest_path), ["/data"]);
assert.deepEqual(JSON.parse(read(routes.sql.release).manifest).max_grants.sort(), [
  "fs:sql",
  caps.topology.permissions.find((scope) => scope.startsWith("sql:plan:")),
]);
const dep = join(project, "deployment.json"),
  seed = join(work, "index.json"),
  payload = join(work, "payload.json");
write(seed, { ...base, routes: { "policy-index": routes["policy-index"] } });
write(dep, {
  ...base,
  routes,
  execution_store: {
    route: "state",
    contract: "local.execution-store@1",
    identity: "store",
    policy_ref: "network",
  },
});
write(join(project, "fastgentic.json"), {
  ...read(join(project, "fastgentic.json")),
  public: { "network.incident": "incident" },
});
const children = services();
try {
  const model = await children.launch("ollama", ["serve"], {
    stdio: "ignore",
    env: {
      ...process.env,
      OLLAMA_HOST: "127.0.0.1:49312",
      OLLAMA_MODELS: cache,
      OLLAMA_NO_CLOUD: "1",
    },
  });
  const peer = await children.launch(
    process.execPath,
    [join(root, "examples/travel/mcp/peer.mjs"), join(work, "calendar.json")],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  await supplierReady(peer, 49313);
  let ready = false;
  for (let i = 0; i < 100; i++) {
    if (model.exitCode !== null)
      throw new Error("Ollama exited. Free port 49312 and retry.");
    try {
      const r = await fetch("http://127.0.0.1:49312/api/tags", {
        signal: AbortSignal.timeout(1000),
      });
      ready = r.ok;
    } catch {}
    if (ready) break;
    await delay(200);
  }
  if (!ready) throw new Error("Local model readiness timeout");
  const warm = await fetch("http://127.0.0.1:49312/api/generate", {
    method: "POST",
    body: JSON.stringify({
      model: "gemma3:latest",
      prompt: "",
      stream: false,
      keep_alive: "15m",
    }),
    signal: AbortSignal.timeout(240000),
  });
  assert.ok((await warm.json()).done);
  write(payload, {
    op: "upsert",
    id: "optical-link",
    expected: 0,
    access: "operations",
    text: "Inspect optical link and confirm power on site. Record a field engineer confirmation before closure.",
  });
  assert.equal(
    (
      await native(host, [
        "run",
        seed,
        "indexer",
        "policy-index",
        "local.policy-index@1",
        payload,
      ])
    ).version,
    1,
  );
  write(join(project, "input.json"), { node: "edge-a" });
  // Keep the record owner and signed routes fixed. Remove exactly one grant.
  for (const denied of ["invoke:playbooks", "invoke:mcp-client", "invoke:model"]) {
    assert.ok(identities.noc.scopes.includes(denied));
    const restricted = read(dep);
    restricted.identities.noc.scopes = identities.noc.scopes.filter(s => s !== denied);
    const probe = join(work, "restricted.json");
    write(probe, restricted);
    const rejected = await native(host, [
      "run", probe, "noc", "incident", "network.incident@1", join(project, "input.json"),
    ]);
    assert.equal(rejected.status, "failed");
    assert.equal(rejected.failure, "denied");
    assert.equal(rejected.subscription, null);
    assert.equal(rejected.output_json, null);
    console.log("Denied without", denied);
  }
  const cli = await children.launch(
    "fastgentic",
    [
      "run",
      routes.incident.component,
      "--deployment",
      dep,
      "--identity",
      "noc",
    ],
    { cwd: project, stdio: ["ignore", "pipe", "inherit"] },
  );
  await Promise.race([
    once(cli.stdout, "data", { signal: AbortSignal.timeout(120000) }),
    once(cli, "exit").then(() => {
      throw new Error("Local service exited");
    }),
  ]);
  const start = await native(
    "fastgentic",
    ["invoke", "network.incident", "--input", "input.json"],
    { cwd: project },
  );
  assert.equal(start.subscription, "field-edge-a");
  write(payload, { confirmed: true });
  const event = [
    start.execution,
    String(start.revision),
    start.subscription,
    "inspection-1",
    payload,
  ];
  // A denied delivery is deliberately indistinguishable from a missing wait.
  // The authorized actor must still be able to use the exact same revision.
  await assert.rejects(
    native(host, ["deliver", dep, "visitor", ...event]),
    (error) =>
      error.code === 1 && error.stderr.trim() === "event delivery unavailable",
  );
  const receipt = await native(host, ["deliver", dep, "field-tech", ...event]);
  assert.deepEqual(
    await native(host, ["deliver", dep, "field-tech", ...event]),
    receipt,
  );
  const done = await native("fastgentic", ["resume", start.execution], {
    cwd: project,
  });
  const result = JSON.parse(done.output_json);
  assert.equal(done.status, "completed");
  assert.equal(result.confirmed_by, "field-tech");
  assert.equal(result.playbook, "optical-link");
  assert.deepEqual(result.window, { node: "edge-a", scheduled: false });
  assert.ok(result.tokens.output > 0);
  console.log(result);
} finally {
  await children.close();
}
