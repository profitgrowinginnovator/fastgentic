// Bounded 60-second claim SLA on a new isolated store; no clock or database editing during the journey.
import assert from "node:assert/strict";
import { mkdirSync, cpSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import {
  native,
  read,
  write,
  release,
  assets,
  sha,
} from "../travel/runtime.mjs";
const work = resolve(process.argv[2]);
await native("fastgentic", ["init", work]);
for (const dir of ["data", "state", "control"]) mkdirSync(join(work, dir));
const schema = new URL(
    "../../components/providers/sqlite/workforce/",
    import.meta.url,
  ),
  dbPath = join(work, "data/workforce.db");
const db = new DatabaseSync(dbPath);
db.exec(readFileSync(new URL("schema.sql", schema), "utf8"));
db.exec(readFileSync(new URL("sla-schema.sql", schema), "utf8"));
for (const actor of ["alice", "bob", "manager"]) {
  db.prepare("INSERT INTO worker VALUES(?,?,?,?,?)").run(
    "synthetic",
    actor,
    "firm",
    2,
    1,
  );
  db.prepare("INSERT INTO qualification VALUES(?,?,?,?)").run(
    "synthetic",
    actor,
    "EW",
    "review",
  );
  db.prepare("INSERT INTO clearance VALUES(?,?,?)").run(
    "synthetic",
    actor,
    "case",
  );
}
db.close();
write(join(work, "control/sla.json"), {
  schema_version: 1,
  mode: "bounded-demo-sla",
  lease_ms: 60000,
});
const appPermissions = [
  "fs:workforce",
  "invoke:workforce",
  "workforce:collect:case",
  "workforce:offer:case",
];
cpSync(join(assets, "pr-09/human-registry"), join(work, "registry"), {
  recursive: true,
});
const extension = join(work, "registry/human.extension.json");
write(extension, { ...read(extension), permissions: appPermissions });
write(join(work, "application.json"), {
  schema_version: "1.0",
  application_id: "workreview",
  version: "1.0.0",
  capabilities: {
    review: {
      kind: "fastgentic.human@1",
      permissions: appPermissions,
      config: {
        firm: "firm",
        jurisdiction: "EW",
        skill: "review",
        workforce: "workforce",
        contract: "workforce.claim@1",
        operation: "case",
      },
    },
  },
  exports: { review: { protocols: [] } },
});
write(join(work, "fastgentic.json"), {
  ...read(join(work, "fastgentic.json")),
  registry: join(work, "registry"),
});
await native(
  "fastgentic",
  ["build", "application.json", "-o", "application.wasm"],
  { cwd: work },
);
const human = ["fs:workforce", "workforce:claim", "workforce:human"],
  sla = ["fs:sla-profile", "workforce:sla-profile"];
const identity = (actor, scopes) => ({ actor, tenant: "synthetic", scopes });
const identities = {
  engine: identity("synthetic-engine", ["invoke:review", ...appPermissions]),
  store: identity("store", [
    "invoke:state",
    "execution-store.manage",
    "fs:state",
  ]),
  alice: identity("alice", ["invoke:workforce", ...human, ...sla]),
  bob: identity("bob", ["invoke:workforce", ...human, ...sla]),
  manager: identity("manager", [
    "invoke:workforce",
    ...human,
    ...sla,
    "workforce:supervise",
  ]),
  old_no_sla: identity("alice", ["invoke:workforce", ...human]),
};
const routes = {};
let trust;
async function pack(component, name, bindings) {
  write(join(work, "lock.json"), { composed: sha(readFileSync(component)) });
  write(join(work, "bindings.json"), { identities, routes: bindings });
  await native("fastgentic", [
    "package-profile",
    "--component",
    component,
    "--lock",
    join(work, "lock.json"),
    "--bindings",
    join(work, "bindings.json"),
    "--signing-key",
    join(work, ".fastgentic/development.pem"),
    "--key-id",
    "sla-fixture",
    "--tenant",
    "synthetic",
    "--expiry-ms",
    "4102444800000",
    "--output",
    join(work, name),
  ]);
  const cfg = read(join(work, name, "deployment.json"));
  trust = cfg.trust_roots;
  for (const [id, r] of Object.entries(cfg.routes))
    routes[id] = {
      ...r,
      component: resolve(work, name, r.component),
      release: resolve(work, name, r.release),
    };
}
const binding = (capability, contract, max_grants, files = []) => ({
  capability,
  contract,
  max_grants,
  files,
});
const mount = (scope, path, guest_path, read_only) => ({
  scope,
  path: join(work, path),
  guest_path,
  read_only,
});
await pack(join(work, "application.wasm"), "app", {
  review: binding("review", "workreview.review@1", appPermissions),
});
await pack(join(assets, "pr-09/audited-profile/infrastructure.wasm"), "infra", {
  workforce: binding(
    "workforce",
    "workforce.claim@1",
    [
      ...new Set([...human, ...sla, ...appPermissions, "workforce:supervise"]),
    ].filter((s) => s !== "invoke:workforce"),
    [
      mount("fs:workforce", "data", "/data", false),
      mount("fs:sla-profile", "control", "/control", true),
    ],
  ),
  state: binding(
    "execution-store",
    "local.execution-store@1",
    ["fs:state", "execution-store.manage"],
    [mount("fs:state", "state", "/data", false)],
  ),
});
const deployment = join(work, "deployment.json");
write(deployment, {
  identities,
  routes,
  trust_roots: trust,
  resource_policy: read(join(release(), "resource-policy.json")),
  execution_store: {
    identity: "store",
    route: "state",
    contract: "local.execution-store@1",
    policy_ref: "sla-demo",
  },
  execution_limits: { deadline_ms: 180000, fuel: 200000000, dispatch_depth: 8 },
});
// Direct workforce actions use the same scoped provider but do not create a second execution engine.
const direct = join(work, "direct.json");
write(direct, { ...read(deployment), execution_store: undefined });
async function invoke(config, actor, route, contract, input) {
  const file = join(work, "input.json");
  write(file, input);
  return native(join(release(), "fastgentic-host"), [
    "run",
    config,
    actor,
    route,
    contract,
    file,
  ]);
}
const original = sha(
  readFileSync(
    new URL(
      "../house-buying/buyerlegal/documents/original.docx",
      import.meta.url,
    ),
  ),
);
const task = await invoke(
  deployment,
  "engine",
  "review",
  "workreview.review@1",
  { case_id: "case", original, deadline: Date.now() + 900000 },
);
assert.equal(task.status, "waiting");
const call = (actor, input) =>
  invoke(direct, actor, "workforce", "workforce.claim@1", input);
const action = (revision, op, extra = {}) => ({
  task: task.execution,
  revision,
  original,
  action: { op, ...extra },
});
await call("alice", { task: task.execution, revision: 0 });
await assert.rejects(call("manager", action(1, "expire_claim")));
const inspect = () => {
  const db = new DatabaseSync(dbPath, { readOnly: true });
  try {
    return db
      .prepare("SELECT actor,deadline FROM claim_lease WHERE task=?")
      .get(task.execution);
  } finally {
    db.close();
  }
};
const lease = inspect();
await delay(Math.max(0, lease.deadline - Date.now() + 50));
await assert.rejects(call("alice", action(1, "open")));
await assert.rejects(call("old_no_sla", action(1, "open")));
const escalated = await call("manager", action(1, "expire_claim"));
assert.equal(escalated.phase, "escalated");
await assert.rejects(call("manager", action(1, "expire_claim")));
await assert.rejects(
  call("manager", action(2, "reassign", { actor: "unqualified" })),
);
const reassigned = await call(
  "manager",
  action(2, "reassign", { actor: "bob" }),
);
assert.equal(reassigned.phase, "claimed");
const opened = await call("bob", action(3, "open"));
await assert.rejects(call("alice", action(3, "open")));
assert.equal(opened.original, original);
const state = new DatabaseSync(join(work, "state/executions.sqlite"), {
  readOnly: true,
});
try {
  const record = JSON.parse(
    state
      .prepare("SELECT record FROM executions WHERE id=?")
      .get(task.execution).record,
  );
  assert.equal(record.status, "waiting");
  assert.equal(record.id, task.execution);
  assert.equal(record.revision, task.revision);
} finally {
  state.close();
}
console.log(
  JSON.stringify({
    scenario: "unresponsive-conveyancer",
    profile: "bounded-demo-sla",
    lease_ms: 60000,
    execution: task.execution,
    expired_claim_denied: true,
    missing_profile_bypass_denied: true,
    unqualified_reassignment_denied: true,
    assigned_actor: inspect().actor,
    waiting_execution_retained: true,
    result: "passed",
  }),
);
