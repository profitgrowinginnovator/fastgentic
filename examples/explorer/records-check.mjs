// Disposable signed inspector workspace. Keep failure probes out of the demo graph.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { prepareInspectionFixture } from "./fixture.mjs";
import { native, read, release, write } from "../travel/runtime.mjs";

const root = resolve(process.argv[2]);
mkdirSync(root, { mode: 0o700 });
const { work } = await prepareInspectionFixture(
  join(root, "network"),
  "network",
);
const deployment = join(work, "deployment.json");
const config = read(deployment);
const sql = config.routes.sql;
const plan = read(join(work, "example.json")).local_plan;
const get = "sql:plan:" + plan.digest;
assert.deepEqual(Object.keys(config.identities).sort(), ["store", "worker"]);
assert.equal(existsSync(join(work, "statements")), false);
assert.deepEqual(
  sql.files.map((f) => f.guest_path),
  ["/data"],
);
assert.deepEqual(
  config.identities.worker.scopes.filter((s) => s.startsWith("sql:")),
  [get],
);
assert.deepEqual(JSON.parse(read(sql.release).manifest).max_grants.sort(), [
  "fs:sql",
  get,
]);
const db = join(work, "sql/business.sqlite");
const before = readFileSync(db);
const input = join(root, "query.json");
async function run(route, contract, data) {
  write(input, data);
  return native(join(release(), "fastgentic-host"), [
    "run",
    deployment,
    "worker",
    route,
    contract,
    input,
  ]);
}
const found = await run("topology", "dispatch.topology@1", {
  id: plan.arguments.node,
});
assert.equal(found.status, "completed");
assert.deepEqual(JSON.parse(found.output_json), {
  node: "edge-a",
  link: "down",
  engineer: "field-tech",
});
const absent = await run("topology", "dispatch.topology@1", { id: "absent" });
assert.equal(absent.status, "failed");
assert.equal(absent.failure, "conflict");
assert.equal(absent.subscription, null);
assert.equal(absent.output_json, null);
// Reuse the shipped worker identity and original signed SQL route. A direct
// provider probe has no execution store, so denied writes leave no case.
const probe = join(root, "provider.json");
write(probe, {
  identities: { worker: config.identities.worker },
  trust_roots: config.trust_roots,
  resource_policy: config.resource_policy,
  routes: { sql },
});
const topology = read(join(work, "application.json")).capabilities.topology
  .config;
function request(operation, args) {
  write(input, { records: { ...topology, operation }, arguments: args });
  return native(join(release(), "fastgentic-host"), [
    "run",
    probe,
    "worker",
    "sql",
    "local.sql@1",
    input,
  ]);
}
assert.equal(
  (await request(topology.operation, { id: "edge-a" })).link,
  "down",
);
await assert.rejects(
  request(
    { op: "transaction", changes: plan.changes },
    { ...plan.arguments, request_id: "write", node: "absent" },
  ),
  (error) => error.code === 1 && JSON.parse(error.stderr).code === "denied",
);
assert.deepEqual(readFileSync(db), before);
console.log(
  "Signed delegated lookup, isolated grants and terminal missing-device conflict passed",
);
