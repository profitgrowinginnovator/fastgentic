// Real signed invoice and network executions for generic inspector qualification.
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  readFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import assert from "node:assert/strict";
import {
  native,
  read,
  write,
  release,
  assets,
  sha,
} from "../travel/runtime.mjs";
export async function prepareInspectionFixture(
  directory,
  kind,
  { execute = true } = {},
) {
  const work = resolve(directory);
  const network = kind === "network";
  await native("fastgentic", [
    "init",
    work,
    ...(network ? ["--example", "devices"] : []),
  ]);
  const tenant = "synthetic-" + kind;
  mkdirSync(join(work, "state"));
  const dispatch = network
    ? read(new URL("./dispatch.template.json", import.meta.url))
    : null;
  const max = dispatch?.capabilities.lookup.permissions ?? [];
  const infrastructure = join(assets, "pr-20/observer/infrastructure.wasm");
  const host = join(release(), "fastgentic-host");
  const identities = {
    worker: {
      tenant,
      actor: "synthetic-" + kind + "-worker",
      scopes: network ? ["invoke:lookup", ...max] : ["invoke:validate"],
    },
    store: {
      tenant,
      actor: "store",
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  const routes = {};
  let trust;
  async function pack(
    component,
    name,
    bindings,
    directory = work,
    principals = identities,
  ) {
    write(join(directory, "lock-" + name + ".json"), {
      composed: sha(readFileSync(component)),
    });
    write(join(directory, "bindings-" + name + ".json"), {
      identities: principals,
      routes: bindings,
    });
    await native("fastgentic", [
      "package-profile",
      "--component",
      component,
      "--lock",
      join(directory, "lock-" + name + ".json"),
      "--bindings",
      join(directory, "bindings-" + name + ".json"),
      "--signing-key",
      join(work, ".fastgentic/development.pem"),
      "--key-id",
      "fixture",
      "--tenant",
      tenant,
      "--expiry-ms",
      "4102444800000",
      "--output",
      join(directory, name),
    ]);
    const config = read(join(directory, name, "deployment.json"));
    if (directory !== work) return;
    trust = config.trust_roots;
    for (const [id, r] of Object.entries(config.routes))
      routes[id] = {
        ...r,
        component: resolve(work, name, r.component),
        release: resolve(work, name, r.release),
      };
  }
  const bind = (capability, contract, max_grants, files = []) => ({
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
  let sql, expected;
  if (network) {
    const app = join(work, "application.json");
    const { local_plan: plan } = read(join(work, "example.json"));
    const topology = read(app).capabilities[plan.capability];
    assert.deepEqual(
      topology.config,
      read(new URL("../network/records.json", import.meta.url)),
    );
    assert.deepEqual(
      dispatch.capabilities.lookup.config.steps[0].child.scopes,
      topology.permissions,
    );
    assert.deepEqual(topology.permissions, [
      "invoke:sql",
      "fs:sql",
      "sql:plan:" + plan.digest,
    ]);
    assert.deepEqual(
      max,
      ["delegate:topology", "invoke:topology", ...topology.permissions].sort(),
    );
    dispatch.capabilities.topology = topology;
    write(app, dispatch);
    const registry = join(work, ".fastgentic/registry");
    const flow = join(registry, "flow.extension.json");
    write(flow, { ...read(flow), permissions: max });
    // Use the paired source-built reader and provider for new workspaces.
    const sor = join(registry, "sor.extension.json");
    const extension = read(sor);
    const reader = join(registry, "sor-runtime.wasm");
    copyFileSync(join(assets, "pr-20/observer/sor-runtime.wasm"), reader);
    extension.runtime = {
      ...extension.runtime,
      path: "sor-runtime.wasm",
      sha256: sha(readFileSync(reader)),
    };
    write(sor, extension);
    // A new synthetic dispatch application uses its own signed profile.
    // The local devices launcher contract only describes the original app.
    const config = read(join(work, "fastgentic.json"));
    delete config.record_template;
    delete config.local_record_contract;
    config.public = { "dispatch.lookup": "lookup" };
    config.scopes = identities.worker.scopes;
    write(join(work, "fastgentic.json"), config);
    await native(
      "fastgentic",
      ["build", "application.json", "-o", "application.wasm"],
      { cwd: work },
    );
    await pack(join(work, "application.wasm"), "dispatch", {
      lookup: bind("lookup", "dispatch.lookup@1", max),
      topology: bind("topology", "dispatch.topology@1", topology.permissions),
    });

    const { node, link, engineer } = plan.arguments;
    expected = { node, link, engineer };
    mkdirSync(join(work, "sql"));
    const provider = (grants) =>
      bind(
        "sql",
        "local.sql@1",
        ["fs:sql", ...grants],
        [mount("fs:sql", "sql", "/data", false)],
      );
    sql = provider(["sql:plan:" + plan.digest]);
    // Only the disposable setup deployment can migrate or seed. Its actor
    // owns the scoped fixture row and the worker receives only the get plan.
    const setup = mkdtempSync(join(tmpdir(), "explorer-seed-"));
    try {
      const grants = [plan.migration, plan.seed].map(
        (pin) => "sql:plan:" + pin,
      );
      await pack(infrastructure, "setup", { sql: provider(grants) }, setup, {
        seed: {
          tenant,
          actor: identities.worker.actor,
          scopes: ["invoke:sql", "fs:sql", ...grants],
        },
      });
      const path = join(setup, "setup/deployment.json");
      const input = join(setup, "input.json");
      for (const [operation, args] of [
        [{ op: "migrate", dry_run: false }, {}],
        [{ op: "transaction", changes: plan.changes }, plan.arguments],
      ]) {
        write(input, {
          records: { ...topology.config, operation },
          arguments: args,
        });
        const receipt = await native(host, [
          "run",
          path,
          "seed",
          "sql",
          "local.sql@1",
          input,
        ]);
        if (operation.op === "transaction")
          assert.equal(receipt.committed, true);
      }
    } finally {
      rmSync(setup, { recursive: true, force: true });
    }
  } else {
    const config = read(join(work, "fastgentic.json"));
    config.public = { "invoice.validate": "validate" };
    write(join(work, "fastgentic.json"), config);
    const definition = read(
      new URL("../invoice/application.json", import.meta.url),
    );
    definition.capabilities = { validate: definition.capabilities.validate };
    definition.exports = { validate: { protocols: [] } };
    write(join(work, "application.json"), definition);
    await native(
      "fastgentic",
      ["build", "application.json", "-o", "application.wasm"],
      { cwd: work },
    );
    await pack(join(work, "application.wasm"), "invoice", {
      validate: bind("validate", "invoice.validate@1", []),
    });
  }
  await pack(infrastructure, "infrastructure", {
    state: bind(
      "execution-store",
      "local.execution-store@1",
      ["execution-store.manage", "fs:state"],
      [mount("fs:state", "state", "/data", false)],
    ),
    ...(network ? { sql } : {}),
  });
  const config = {
    identities,
    routes,
    trust_roots: trust,
    resource_policy: read(join(release(), "resource-policy.json")),
    execution_store: {
      identity: "store",
      route: "state",
      contract: "local.execution-store@1",
      policy_ref: "synthetic",
    },
    execution_limits: {
      deadline_ms: 60000,
      fuel: 200000000,
      dispatch_depth: 8,
    },
  };
  write(join(work, "deployment.json"), config);
  const input = join(work, "input.json");
  write(input, network ? { node: expected.node } : { approved: true });
  const configFile = join(work, "deployment.json");
  if (!execute) return { work, execution: null };
  const result = await native(host, [
    "run",
    configFile,
    "worker",
    network ? "lookup" : "validate",
    network ? "dispatch.lookup@1" : "invoice.validate@1",
    input,
  ]);
  if (network) {
    if (
      result.status !== "waiting" ||
      !result.subscription.startsWith("child:")
    )
      throw Error("Network did not delegate");
    const child = result.subscription.slice(6);
    const childResult = await native(host, [
      "resume",
      configFile,
      "worker",
      child,
    ]);
    assert.equal(childResult.status, "completed");
    assert.deepEqual(JSON.parse(childResult.output_json), expected);
    const completed = await native(host, [
      "resume",
      configFile,
      "worker",
      result.execution,
    ]);
    if (completed.status !== "completed")
      throw Error("Network fixture did not complete");
    assert.deepEqual(JSON.parse(completed.output_json), expected);
  }
  return { work, execution: result.execution };
}
