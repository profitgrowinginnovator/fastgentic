// Real signed invoice and network executions for generic inspector qualification.
import { mkdirSync, copyFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import {
  native,
  read,
  write,
  release,
  assets,
  sha,
} from "../travel/runtime.mjs";
import { readFileSync } from "node:fs";
export async function prepareInspectionFixture(directory, kind, { execute = true } = {}) {
  const work = resolve(directory);
  await native("fastgentic", ["init", work]);
  const tenant = "synthetic-" + kind;
  for (const dir of ["state", "sql", "statements"]) mkdirSync(join(work, dir));
  const db = new DatabaseSync(join(work, "sql/business.sqlite"));
  db.exec(
    "PRAGMA user_version=1;CREATE TABLE device(node TEXT PRIMARY KEY,link TEXT NOT NULL,engineer TEXT NOT NULL);INSERT INTO device VALUES('edge-a','down','field-tech');",
  );
  db.close();
  writeFileSync(
    join(work, "statements/read_node.sql"),
    "SELECT node,link,engineer FROM device WHERE node=?",
  );
  const max =
    kind === "network"
      ? read(join(assets, "pr-12/dispatch/definition.json")).capabilities.lookup
          .permissions
      : [];
  const identities = {
    worker: {
      tenant,
      actor: "synthetic-" + kind + "-worker",
      scopes:
        kind === "network" ? ["invoke:lookup", ...max] : ["invoke:validate"],
    },
    store: {
      tenant,
      actor: "store",
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  const routes = {};
  let trust;
  async function pack(component, name, bindings) {
    write(join(work, "lock-" + name + ".json"), {
      composed: sha(readFileSync(component)),
    });
    write(join(work, "bindings-" + name + ".json"), {
      identities,
      routes: bindings,
    });
    await native("fastgentic", [
      "package-profile",
      "--component",
      component,
      "--lock",
      join(work, "lock-" + name + ".json"),
      "--bindings",
      join(work, "bindings-" + name + ".json"),
      "--signing-key",
      join(work, ".fastgentic/development.pem"),
      "--key-id",
      "fixture",
      "--tenant",
      tenant,
      "--expiry-ms",
      "4102444800000",
      "--output",
      join(work, name),
    ]);
    const config = read(join(work, name, "deployment.json"));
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
  if (kind === "network") {
    await pack(join(assets, "pr-12/dispatch/application.wasm"), "dispatch", {
      lookup: bind("lookup", "dispatch.lookup@1", max),
    });
    const topology = read(join(assets, "pr-12/application/definition.json"))
      .capabilities.topology;
    await pack(join(assets, "pr-12/application/application.wasm"), "network", {
      topology: bind("topology", "network.topology@1", topology.permissions),
    });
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
  await pack(
    join(assets, "pr-20/observer/infrastructure.wasm"),
    "infrastructure",
    {
      state: bind(
        "execution-store",
        "local.execution-store@1",
        ["execution-store.manage", "fs:state"],
        [mount("fs:state", "state", "/data", false)],
      ),
      sql: bind(
        "sql",
        "local.sql@1",
        ["fs:sql", "sql:read_node"],
        [
          mount("fs:sql", "sql", "/data", false),
          mount("fs:sql", "statements", "/statements", true),
        ],
      ),
    },
  );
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
  write(input, kind === "network" ? { node: "edge-a" } : { approved: true });
  const host = join(release(), "fastgentic-host"),
    configFile = join(work, "deployment.json");
  if (!execute) return { work, execution: null };
  const result = await native(host, [
    "run",
    configFile,
    "worker",
    kind === "network" ? "lookup" : "validate",
    kind === "network" ? "dispatch.lookup@1" : "invoice.validate@1",
    input,
  ]);
  if (kind === "network") {
    if (
      result.status !== "waiting" ||
      !result.subscription.startsWith("child:")
    )
      throw Error("Network did not delegate");
    const child = result.subscription.slice(6);
    await native(host, ["resume", configFile, "worker", child]);
    const completed = await native(host, [
      "resume",
      configFile,
      "worker",
      result.execution,
    ]);
    if (completed.status !== "completed")
      throw Error("Network fixture did not complete");
  }
  return { work, execution: result.execution };
}
