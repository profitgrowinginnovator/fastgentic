// Only the local operator owns this directory, the deployment and the pinned consultant keys.
import {
  cpSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
} from "node:fs";
import {
  createHash,
  createPublicKey,
  randomUUID,
  sign,
  verify,
} from "node:crypto";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { assets, native, read, release, write } from "../../travel/runtime.mjs";
const source = fileURLToPath(new URL("./", import.meta.url));
const terms = { case_id: "FG-CONV-001", revision: 2, price_pence: 61500000 };
const roles = {
  buyer: { actor: "sarah", subscription: "buyer_acceptance" },
  seller: { actor: "james", subscription: "seller_acceptance" },
};
const tenant = "local",
  contract = "coordinator.agree@1";
export async function prepare(dir) {
  dir = resolve(dir);
  await native("fastgentic", ["init", dir]);
  for (const file of ["application.json", "records.json"])
    copyFileSync(join(source, file), join(dir, file));
  const registry = join(dir, ".fastgentic/registry");
  cpSync(join(assets, "pr-15/registry"), registry, { recursive: true });
  const records = read(join(source, "records.json")).capabilities,
    flow = read(join(source, "application.json")).capabilities.agree;
  for (const [name, permissions] of [
    ["sor", Object.values(records).flatMap((r) => r.permissions)],
    ["flow", flow.permissions],
  ]) {
    const file = join(registry, name + ".extension.json");
    write(file, {
      ...read(file),
      permissions: [...new Set(permissions)].sort(),
    });
  }
  write(join(dir, "fastgentic.json"), {
    ...read(join(dir, "fastgentic.json")),
    registry: ".fastgentic/registry",
    public: { "coordinator.agree": "agree" },
    scopes: [],
  });
  await native(
    "fastgentic",
    ["build", "application.json", "-o", "application.wasm"],
    { cwd: dir },
  );
  await native(
    "fastgentic",
    ["build", "infrastructure.json", "-o", "infrastructure.wasm"],
    { cwd: dir },
  );
  for (const name of ["state", "sql"])
    mkdirSync(join(dir, name), { mode: 0o700 });
  cpSync(join(source, "statements"), join(dir, "statements"), {
    recursive: true,
  });
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"));
  try {
    db.exec(readFileSync(join(source, "schema.sql"), "utf8"));
  } finally {
    db.close();
  }
  const identities = {
    engine: {
      actor: "coordinator",
      tenant,
      scopes: ["invoke:agree", ...flow.permissions],
    },
    store: {
      actor: "store",
      tenant,
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  for (const [role, { actor, subscription }] of Object.entries(roles))
    identities[role] = { actor, tenant, scopes: ["deliver:" + subscription] };
  const routes = {};
  for (const [key, manifest] of Object.entries(
    read(join(dir, "application.routes.json")),
  )) {
    const path = join(dir, key + ".release.json");
    write(path, manifest);
    routes[key] = { component: join(dir, "application.wasm"), release: path };
  }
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
  write(join(dir, "bindings.json"), { routes: bindings, identities });
  write(join(dir, "lock.json"), {
    composed: createHash("sha256")
      .update(readFileSync(join(dir, "infrastructure.wasm")))
      .digest("hex"),
  });
  await native(
    "fastgentic",
    [
      "package-profile",
      "--component",
      "infrastructure.wasm",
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
      "4102444800000",
      "--output",
      "profile",
    ],
    { cwd: dir },
  );
  const infra = read(join(dir, "profile/deployment.json"));
  for (const [alias, r] of Object.entries(infra.routes))
    routes[alias] = {
      ...r,
      component: join(dir, "profile", r.component),
      release: join(dir, "profile", r.release),
      infrastructure: true,
    };
  write(join(dir, "deployment.json"), {
    identities,
    routes,
    trust_roots: infra.trust_roots,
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
export async function open(dir) {
  const r = await host(dir, "run", "engine", "agree", contract, terms);
  write(join(dir, "offer-" + r.execution + ".json"), terms);
  return r;
}
export async function advance(dir, state) {
  for (let n = 0; n < 32 && state.status === "runnable"; n++)
    state = await host(dir, "resume", "engine", state.execution);
  if (state.status === "runnable") throw Error("Transition budget exhausted");
  return state;
}
// The operator provisions the verifier file. Private signing keys belong to the actors.
export function provision(dir, publicKeys) {
  if (existsSync(join(dir, "actors.json"))) throw Error("Already provisioned");
  const fingerprints = Object.keys(roles).map((role) => {
    const key = createPublicKey(publicKeys[role]);
    if (key.asymmetricKeyType !== "ed25519")
      throw Error("Expected an Ed25519 key for " + role);
    return key.export({ type: "spki", format: "der" }).toString("hex");
  });
  if (new Set(fingerprints).size !== fingerprints.length)
    throw Error("Independent principals require distinct keys");
  write(
    join(dir, "actors.json"),
    Object.fromEntries(
      Object.entries(roles).map(([role, identity]) => [
        role,
        {
          ...identity,
          tenant,
          case_id: terms.case_id,
          enabled: true,
          publicKey: publicKeys[role],
        },
      ]),
    ),
  );
}
function message(v) {
  return Buffer.from(
    JSON.stringify([
      "fastgentic.offer-consent.v1",
      v.role,
      v.tenant,
      v.case_id,
      v.offer_revision,
      v.price_pence,
      v.execution,
      v.revision,
      v.subscription,
      v.event_id,
      v.choice,
      v.expires,
    ]),
  );
}
export function makeDecision(
  role,
  state,
  choice,
  key,
  expires = Date.now() + 60000,
) {
  const vote = {
    role,
    tenant,
    case_id: terms.case_id,
    offer_revision: terms.revision,
    price_pence: terms.price_pence,
    execution: state.execution,
    revision: state.revision,
    subscription: state.subscription,
    event_id: randomUUID(),
    choice,
    expires,
  };
  return {
    ...vote,
    signature: sign(null, message(vote), key).toString("base64"),
  };
}
export async function deliver(dir, v) {
  if (
    !v ||
    typeof v.role !== "string" ||
    !Number.isSafeInteger(v.revision) ||
    v.revision < 1 ||
    typeof v.signature !== "string" ||
    !/^[0-9a-f-]{36}$/.test(v.event_id)
  )
    throw Error("Invalid decision");
  const actor = Object.hasOwn(roles, v.role)
    ? read(join(dir, "actors.json"))[v.role]
    : null;
  if (
    !actor?.enabled ||
    actor.actor !== roles[v.role].actor ||
    actor.subscription !== v.subscription ||
    actor.case_id !== v.case_id ||
    actor.tenant !== v.tenant ||
    !Number.isSafeInteger(v.expires) ||
    v.expires <= Date.now() ||
    !["accept", "decline"].includes(v.choice) ||
    !/^local-[0-9]+-[0-9]+$/.test(v.execution) ||
    !verify(
      null,
      message(v),
      actor.publicKey,
      Buffer.from(v.signature, "base64"),
    )
  )
    throw Error("Unauthorised decision");
  const offer = read(join(dir, "offer-" + v.execution + ".json"));
  if (
    offer.case_id !== v.case_id ||
    offer.revision !== v.offer_revision ||
    offer.price_pence !== v.price_pence
  )
    throw Error("Offer mismatch");
  // Preserve the signed instruction before delivery. The execution store owns event replay.
  const receipts = new DatabaseSync(join(dir, "signed-decisions.sqlite"));
  try {
    receipts.exec(
      "CREATE TABLE IF NOT EXISTS decision(execution TEXT,event_id TEXT,envelope TEXT NOT NULL,signature TEXT NOT NULL,receipt TEXT,PRIMARY KEY(execution,event_id)) STRICT",
    );
    const envelope = message(v).toString();
    receipts
      .prepare(
        "INSERT INTO decision(execution,event_id,envelope,signature) VALUES(?,?,?,?) ON CONFLICT(execution,event_id) DO NOTHING",
      )
      .run(v.execution, v.event_id, envelope, v.signature);
    const stored = receipts
      .prepare("SELECT * FROM decision WHERE execution=? AND event_id=?")
      .get(v.execution, v.event_id);
    if (stored.envelope !== envelope || stored.signature !== v.signature)
      throw Error("Conflicting signed event");
    if (stored.receipt !== null) return JSON.parse(stored.receipt);
    const result = await host(
      dir,
      "deliver",
      v.role,
      v.execution,
      String(v.revision),
      v.subscription,
      v.event_id,
      { choice: v.choice },
    );
    receipts
      .prepare("UPDATE decision SET receipt=? WHERE execution=? AND event_id=?")
      .run(JSON.stringify(result), v.execution, v.event_id);
    return result;
  } finally {
    receipts.close();
  }
}
