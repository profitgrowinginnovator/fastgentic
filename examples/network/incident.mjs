import { services } from "../services.mjs";
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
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
  sha,
} from "../travel/runtime.mjs";
import { models } from "../models.mjs";
if (process.argv.length !== 3)
  throw new Error("Usage: node examples/network/incident.mjs NEW_PROJECT");
process.umask(0o077);
const project = resolve(process.argv[2]),
  out = join(assets, "pr-12"),
  app = join(out, "application/application.wasm"),
  infra = join(out, "infrastructure.wasm");
const caps = read(join(out, "application/definition.json")).capabilities;
const cache = join(assets, "pr-07/embedding-models");
await models(["gemma3/latest", "all-minilm/22m"], cache);
const host = join(release(), "fastgentic-host");
execFileSync("fastgentic", ["init", project], { timeout: 30000 });
const work = join(project, ".fastgentic/fixture");
mkdirSync(work);
for (const name of ["sql", "state", "statements", "index", "peer"])
  mkdirSync(join(work, name));
copyFileSync(
  join(root, "examples/network/read_node.sql"),
  join(work, "statements/read_node.sql"),
);
const db = new DatabaseSync(join(work, "sql/business.sqlite"));
try {
  db.exec(
    "CREATE TABLE device(node TEXT PRIMARY KEY,link TEXT NOT NULL,engineer TEXT NOT NULL); INSERT INTO device VALUES('edge-a','down','field-tech'); PRAGMA user_version=1",
  );
} finally {
  db.close();
}
const bearer = randomBytes(32).toString("hex");
write(join(work, "peer/connection.json"), {
  address: "127.0.0.1:49313",
  bearer,
});
write(join(work, "calendar.json"), { role: "calendar", port: 49313, bearer });
const sql = caps.topology.permissions,
  rag = caps.playbooks.permissions,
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
  sql: binding("sql", "local.sql@1", sql, [
    mount("fs:sql", "sql", "/data", false),
    mount("fs:sql", "statements", "/statements"),
  ]),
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
  write(join(work, "bindings.json"), { routes: bindings, identities });
  write(join(work, "lock.json"), { composed: sha(readFileSync(component)) });
  const folder = join(work, name);
  await native("fastgentic", [
    "package-profile",
    "--component",
    component,
    "--lock",
    join(work, "lock.json"),
    "--bindings",
    join(work, "bindings.json"),
    "--signing-key",
    join(project, ".fastgentic/development.pem"),
    "--key-id",
    "development",
    "--tenant",
    "synthetic",
    "--expiry-ms",
    "4102444800000",
    "--output",
    folder,
  ]);
  const cfg = read(join(folder, "deployment.json"));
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
  await Promise.race([
    once(peer.stdout, "data", { signal: AbortSignal.timeout(10000) }),
    once(peer, "exit").then(() => {
      throw new Error("Calendar exited");
    }),
  ]);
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
    (error) => error.code === 1 && error.stderr.trim() === "event delivery unavailable",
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
