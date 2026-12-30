// Offline provisioning for disposable signed fixtures only. All writes
// go through the same scoped records provider as the launched application.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { native, read, write, sha, release } from "./travel/runtime.mjs";

export async function packageFixture({
  directory,
  project,
  name,
  component,
  identities,
  routes,
  tenant,
  keyId,
}) {
  const lock = join(directory, "lock-" + name + ".json");
  const bindings = join(directory, "bindings-" + name + ".json");
  const folder = join(directory, name);
  write(lock, { composed: sha(readFileSync(component)) });
  write(bindings, { identities, routes });
  await native("fastgentic", [
    "package-profile",
    "--component",
    component,
    "--lock",
    lock,
    "--bindings",
    bindings,
    "--signing-key",
    join(project, ".fastgentic/development.pem"),
    "--key-id",
    keyId,
    "--tenant",
    tenant,
    "--expiry-ms",
    "4102444800000",
    "--output",
    folder,
  ]);
  return read(join(folder, "deployment.json"));
}

export async function provisionRecordFixture({
  project,
  data,
  infrastructure,
  owner,
  additionalOwners = [],
  capability,
  plan,
}) {
  const { tenant } = owner;
  const owners = [owner, ...additionalOwners];
  const get = capability.permissions.find((scope) =>
    scope.startsWith("sql:plan:"),
  );
  assert.match(get, /^sql:plan:[0-9a-f]{64}$/);
  for (const principal of owners) assert.ok(principal.scopes.includes(get));
  assert.equal(capability.config.operation.op, "get");
  assert.deepEqual([...capability.permissions].sort(), [
    "fs:sql",
    "invoke:sql",
    get,
  ]);
  const seeded = Object.hasOwn(plan, "seed");
  if (!seeded) {
    assert.equal(plan.changes, undefined);
    assert.equal(plan.arguments, undefined);
  }
  const setupGrants = (seeded ? [plan.migration, plan.seed] : [plan.migration]).map(
    (pin) => "sql:plan:" + pin,
  );
  assert.ok(
    setupGrants.every(
      (grant) =>
        grant !== get && owners.every((o) => !o.scopes.includes(grant)),
    ),
  );
  mkdirSync(data, { mode: 0o700 });
  const provider = (grants) => ({
    capability: "sql",
    contract: "local.sql@1",
    max_grants: ["fs:sql", ...grants],
    files: [
      { scope: "fs:sql", path: data, guest_path: "/data", read_only: false },
    ],
  });
  const setup = mkdtempSync(join(tmpdir(), "record-setup-"));
  try {
    await packageFixture({
      directory: setup,
      project,
      name: "setup",
      component: infrastructure,
      identities: Object.fromEntries(
        owners.map((o, i) => {
          assert.equal(o.tenant, tenant);
          return [
            "seed" + i,
            {
              tenant,
              actor: o.actor,
              scopes: ["invoke:sql", "fs:sql", ...setupGrants],
            },
          ];
        }),
      ),
      routes: { sql: provider(setupGrants) },
      tenant,
      keyId: "setup",
    });
    const deployment = join(setup, "setup/deployment.json");
    const input = join(setup, "input.json");
    for (const [identity, operation, args] of [
      ["seed0", { op: "migrate", dry_run: false }, {}],
      ...(seeded ? owners : []).map((_, i) => [
        "seed" + i,
        { op: "transaction", changes: plan.changes },
        plan.arguments,
      ]),
    ]) {
      write(input, {
        records: { ...capability.config, operation },
        arguments: args,
      });
      const result = await native(join(release(), "fastgentic-host"), [
        "run",
        deployment,
        identity,
        "sql",
        "local.sql@1",
        input,
      ]);
      if (operation.op === "transaction") assert.equal(result.committed, true);
    }
  } finally {
    rmSync(setup, { recursive: true, force: true });
  }
  return provider([get]);
}
