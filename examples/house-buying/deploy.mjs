import plans from "../../sdk/tests/house-record-plan.cjs";
import { installTransitions } from "../../sdk/tests/record-transitions.mjs";
import { installEvents } from "../../sdk/tests/record-events.mjs";
import { installReceipts } from "../../sdk/tests/record-receipts.mjs";
import {
  cpSync,
  existsSync,
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
  readdirSync,
  rmSync,
} from "node:fs";
import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { assets, native, read, release, write } from "../travel/runtime.mjs";

// Export flattens source modules. Keep the compiler's 64 KiB per-file
// contract and rebuild solely from exported data, including dependency pins.
async function rebuildExport(dir, derived) {
  const bytes = readFileSync(join(dir, "canonical.json"));
  const build = (source) =>
    native("fastgentic", ["build", source, "-o", "roundtrip.wasm"], {
      cwd: dir,
    });
  const limit = 65536;

  // Number conversion rounds signed 64-bit schema bounds. Preserve each
  // numeric token so the registered contracts and resulting WASM stay exact.
  const { capabilities, ...definition } = JSON.parse(
    bytes.toString("utf8"),
    (_, value, context) =>
      typeof value === "number" ? JSON.rawJSON(context.source) : value,
  );
  // Re-derive compiler-owned contracts from the pinned definitions. Keep
  // explicit grants and dependency pins. The caller requires byte equality
  // with the original signed WASM before installing either profile.
  for (const cap of Object.values(capabilities)) {
    if (!derived.has(cap.kind)) continue;
    delete cap.input_schema;
    delete cap.output_schema;
    delete cap.effects;
  }
  const scratch = mkdtempSync(join(dir, "rebuild-"));
  try {
    const modules = [];
    let entries = [];
    const save = () => {
      const name = "part-" + modules.length + ".json";
      write(join(scratch, name), { capabilities: Object.fromEntries(entries) });
      modules.push(name);
      entries = [];
    };
    for (const entry of Object.entries(capabilities)) {
      const next = { capabilities: Object.fromEntries([...entries, entry]) };
      if (entries.length && Buffer.byteLength(JSON.stringify(next)) + 1 > limit)
        save();
      entries.push(entry);
    }
    if (entries.length) save();
    const main = join(scratch, "application.json");
    write(main, { ...definition, $include: modules });
    return await build(main);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export async function deployFirm(
  dir,
  source,
  tenant,
  identities,
  configureInfrastructure,
  filters,
  eventPlans = {},
) {
  dir = resolve(dir);
  await native("fastgentic", ["init", dir]);
  for (const file of ["application.json", "records.json"])
    copyFileSync(join(source, file), join(dir, file));
  const registry = join(dir, ".fastgentic/registry");
  cpSync(join(assets, "pr-15/registry"), registry, { recursive: true });
  const records = read(join(source, "records.json")).capabilities,
    application = read(join(source, "application.json"));
  const kinds = { sor: Object.values(records), flow: [], parallel: [] };
  for (const cap of Object.values(application.capabilities)) {
    const kind = cap.kind.split(".")[1].split("@")[0];
    if (!kinds[kind])
      throw Error("Unknown fixture capability kind: " + cap.kind);
    kinds[kind].push(cap);
  }
  const derived = new Set();
  for (const [name, items] of Object.entries(kinds)) {
    if (!items.length) continue;
    if (name === "parallel") {
      const built = join(assets, "pr-17/parallel-registry");
      for (const file of ["parallel.extension.json", "parallel.wasm"])
        copyFileSync(join(built, file), join(registry, file));
    }
    const file = join(registry, name + ".extension.json");
    const extension = read(file);
    if (extension.derived_contracts === true) derived.add(extension.id);
    write(file, {
      ...extension,
      permissions: [...new Set(items.flatMap((c) => c.permissions))].sort(),
    });
  }
  write(join(dir, "fastgentic.json"), {
    ...read(join(dir, "fastgentic.json")),
    registry: ".fastgentic/registry",
    public: Object.fromEntries(
      Object.keys(application.exports).map((k) => [
        application.application_id + "." + k,
        k,
      ]),
    ),
    scopes: [],
  });
  const applicationBuild = await native(
    "fastgentic",
    ["build", "application.json", "-o", "application.wasm"],
    { cwd: dir },
  );
  await native(
    "fastgentic",
    ["export", "application.wasm", "-o", "canonical.json"],
    { cwd: dir },
  );
  const rebuilt = await rebuildExport(dir, derived);
  assert.equal(rebuilt.sha256, applicationBuild.sha256);
  assert.deepEqual(
    readFileSync(join(dir, "application.wasm")),
    readFileSync(join(dir, "roundtrip.wasm")),
  );
  console.log(
    "Reproducible signed profile input",
    application.application_id,
    rebuilt.sha256,
  );
  const infrastructure = configureInfrastructure?.(dir, tenant);
  if (infrastructure) {
    const bytes = readFileSync(
      join(infrastructure.source, "infrastructure.wasm"),
    );
    assert.equal(
      createHash("sha256").update(bytes).digest("hex"),
      read(join(infrastructure.source, "lock.json")).composed,
    );
    copyFileSync(
      join(infrastructure.source, "definition.json"),
      join(dir, "infrastructure.json"),
    );
    writeFileSync(join(dir, "infrastructure.wasm"), bytes);
  } else {
    await native(
      "fastgentic",
      ["build", "infrastructure.json", "-o", "infrastructure.wasm"],
      { cwd: dir },
    );
  }
  for (const name of ["state", "sql"])
    mkdirSync(join(dir, name), { mode: 0o700 });
  const staged = existsSync(join(source, "schema.sql"));
  if (staged) cpSync(join(source,"statements"),join(dir,"statements"),{recursive:true});
  else plans.stage(source,dir);
  const transitionFile = join(source, "transitions.json");
  const receiptFile = join(source, "receipts.json");
  const declarations = filters ?? (existsSync(receiptFile) ? read(receiptFile) : {});
  installReceipts(join(dir, "statements"), records, declarations);
  installTransitions(
    join(dir, "statements"),
    records,
    declarations,
    existsSync(transitionFile) ? read(transitionFile) : { binding: {}, rules: {} },
  );
  installEvents(join(dir, "statements"), records, declarations, eventPlans);
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"));
  try {
    db.exec(readFileSync(join(staged ? source : dir, "schema.sql"), "utf8"));
  } finally {
    db.close();
  }
  const routes = {};
  const appBindings = Object.fromEntries(
    Object.entries({ ...records, ...application.capabilities }).map(
      ([key, cap]) => [
        key,
        {
          capability: key,
          contract: application.application_id + "." + key + "@1",
          max_grants: cap.permissions,
          files: [],
        },
      ],
    ),
  );
  const mount = (scope, path, guest_path, read_only) => ({
    scope,
    path: join(dir, path),
    guest_path,
    read_only,
  });
  const sqlGrants = [
    "fs:sql",
    ...readdirSync(join(dir, "statements")).map((s) => "sql:" + s.slice(0, -4)),
  ];
  const bindings = {
    ...infrastructure?.routes,
    state: {
      capability: "execution-store",
      contract: "local.execution-store@1",
      max_grants: ["execution-store.manage", "fs:state"],
      files: [mount("fs:state", "state", "/data", false)],
    },
    sql: {
      capability: "sql",
      contract: "local.sql@1",
      max_grants: sqlGrants,
      files: [
        mount("fs:sql", "sql", "/data", false),
        mount("fs:sql", "statements", "/statements", true),
      ],
    },
  };
  if (
    Object.values(appBindings).some((b) =>
      b.max_grants.includes("fs:artifacts"),
    )
  ) {
    mkdirSync(join(dir, "artifacts"), { mode: 0o700 });
    bindings.artifacts = {
      capability: "artifacts",
      contract: "local.artifacts@1",
      max_grants: ["fs:artifacts"],
      files: [mount("fs:artifacts", "artifacts", "/data", false)],
    };
  }
  let trust;
  for (const [component, folder, binding] of [
    ["application.wasm", "app-profile", appBindings],
    ["infrastructure.wasm", "profile", bindings],
  ]) {
    write(join(dir, "bindings.json"), { routes: binding, identities });
    write(join(dir, "lock.json"), {
      composed: createHash("sha256")
        .update(readFileSync(join(dir, component)))
        .digest("hex"),
    });
    await native(
      "fastgentic",
      [
        "package-profile",
        "--component",
        component,
        "--lock",
        "lock.json",
        "--bindings",
        "bindings.json",
        "--signing-key",
        ".fastgentic/development.pem",
        "--key-id",
        "development",
        "--tenant",
        tenant,
        "--expiry-ms",
        String(infrastructure?.expiryMs ?? 4102444800000),
        "--output",
        folder,
      ],
      { cwd: dir },
    );
    const packaged = read(join(dir, folder, "deployment.json"));
    trust = packaged.trust_roots;
    for (const [key, r] of Object.entries(packaged.routes))
      routes[key] = {
        ...r,
        component: join(dir, folder, r.component),
        release: join(dir, folder, r.release),
        infrastructure: folder === "profile",
      };
  }
  write(join(dir, "deployment.json"), {
    identities,
    routes,
    trust_roots: trust,
    resource_policy: read(join(release(), "resource-policy.json")),
    execution_limits: {
      deadline_ms: 60000,
      fuel: 200000000,
      dispatch_depth: 8,
    },
    execution_store: {
      identity: "store",
      route: "state",
      contract: "local.execution-store@1",
      policy_ref: "local",
    },
  });
}
export async function host(dir, op, identity, ...args) {
  const path = join(dir, randomUUID() + ".json");
  const data = args.at(-1);
  if (typeof data === "object") {
    write(path, data);
    args[args.length - 1] = path;
  }
  try {
    return await native(join(release(), "fastgentic-host"), [
      op,
      join(dir, "deployment.json"),
      identity,
      ...args,
    ]);
  } finally {
    if (typeof data === "object") rmSync(path, { force: true });
  }
}
