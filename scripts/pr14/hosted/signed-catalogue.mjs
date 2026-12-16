// Prepare a disposable signed deployment for the native qualification screen.
import {
  createHash,
  generateKeyPairSync,
  randomBytes,
  sign,
} from "node:crypto";
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

import { execFileSync } from "node:child_process";

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

if (process.argv[2] === "--build") {
  const [, , , output, compiler, sourceRegistry, guests] = process.argv;
  if (!guests)
    throw new Error(
      "Supply destination, compiler, source registry, and records guest directory",
    );
  mkdirSync(dirname(output), { recursive: true });
  const registry = output + "-registry";
  cpSync(sourceRegistry, registry, { recursive: true });
  const manifest = join(registry, "flow.extension.json");
  const flow = JSON.parse(readFileSync(manifest));
  for (const guest of [flow.runtime, flow.lowering]) {
    const bytes = readFileSync(join(guests, guest.path));
    writeFileSync(join(registry, guest.path), bytes);
    guest.sha256 = sha(bytes);
  }
  writeFileSync(manifest, JSON.stringify(flow));
  const definition = output + ".json";
  execFileSync(process.execPath, [process.argv[1], "--definition", definition]);
  execFileSync(compiler, ["build", definition, registry, output], {
    stdio: "inherit",
  });
  process.exit(0);
}
if (process.argv[2] === "--definition" && process.argv[3]) {
  const source = new URL(
    "../../../sdk/prototypes/rd9/fixtures/service-desk.json",
    import.meta.url,
  );
  const definition = JSON.parse(readFileSync(source));
  // Exercise a same-owner acknowledgement. Independent review is covered by the RD-9 fixture.
  const wait = definition.capabilities.incident.config.steps[0];
  wait.independent = false;
  wait.timeout_ms = 600000;
  delete definition.conversations;
  writeFileSync(process.argv[3], JSON.stringify(definition));
  process.exit(0);
}

const [directory, application, sqlite] = process.argv.slice(2);
if (!directory || !application || !sqlite) {
  throw new Error(
    "Supply a fresh workspace, service desk WASM and SQLite provider WASM",
  );
}
const root = resolve(directory);
mkdirSync(root, { mode: 0o700 });
mkdirSync(join(root, "data"), { mode: 0o700 });
const write = (name, data) => {
  const file = join(root, name);
  writeFileSync(file, JSON.stringify(data), { mode: 0o600 });
  return file;
};
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const tenant = "native-fixture";
const expiry = Date.now() + 3_600_000;
const storeGrants = ["execution-store.manage", "fs:state"];
function route(name, component, capability, contract, grants, options = {}) {
  const manifest = JSON.stringify({
    schema: 1,
    abi: "fastgentic:runtime/application@0.1.0",
    tenant,
    capability,
    contract,
    max_grants: grants,
    sha256: sha(readFileSync(component)),
    valid_until_unix_ms: expiry,
  });
  const release = write(name + ".release.json", {
    key_id: "fixture",
    manifest,
    signature: sign(null, Buffer.from(manifest), privateKey).toString("hex"),
  });
  return { component: resolve(component), release, ...options };
}
const identity = (actor, scopes, identityTenant = tenant) => ({
  tenant: identityTenant,
  actor,
  scopes,
});
write("deployment.json", {
  trust_roots: {
    fixture: {
      public_key: publicKey
        .export({ type: "spki", format: "der" })
        .subarray(-32)
        .toString("hex"),
      valid_until_unix_ms: expiry,
      revoked: false,
    },
  },
  identities: {
    reviewer: identity("reviewer", [
      "invoke:incident",
      "cancel:incident",
      "deliver:approval",
    ]),
    observer: identity("observer", ["invoke:incident"]),
    foreign: identity(
      "foreign",
      ["invoke:incident", "deliver:approval"],
      "foreign-fixture",
    ),
    store: identity("store", ["invoke:state", ...storeGrants]),
  },
  routes: {
    incident: route(
      "incident",
      application,
      "incident",
      "service.incident@1",
      [],
    ),
    state: route(
      "state",
      sqlite,
      "execution-store",
      "local.execution-store@1",
      storeGrants,
      {
        infrastructure: true,
        files: [
          {
            scope: "fs:state",
            path: join(root, "data"),
            guest_path: "/data",
            read_only: false,
          },
        ],
      },
    ),
  },
  execution_stores: {
    [tenant]: {
      route: "state",
      contract: "local.execution-store@1",
      identity: "store",
      policy_ref: "native-fixture",
    },
  },
  execution_limits: { deadline_ms: 120000, fuel: 600000000, dispatch_depth: 8 },
});
write("profile.json", {
  actor: "reviewer",
  workspace_deployment: "deployment.json",
  public: { "service.incident": ["incident", "service.incident@1"] },
});
const credentials = Object.fromEntries(
  ["observer", "foreign"].map((actor) => [
    actor,
    randomBytes(32).toString("hex"),
  ]),
);
write("credentials.json", credentials);
write(
  "principals.json",
  Object.fromEntries(
    Object.entries(credentials).map(([actor, credential]) => [
      actor,
      sha("Bearer " + credential),
    ]),
  ),
);
