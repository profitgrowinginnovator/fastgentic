// Browser test fixture only. Use a fresh signed work::browser_queue_fixture directory.
// The operator signing key lives for this test setup only. No SQL or business decisions here.
import {
  generateKeyPairSync,
  sign,
  randomBytes,
  createHash,
} from "node:crypto";
import { readFileSync, writeFileSync, mkdirSync, cpSync } from "node:fs";
import { resolve } from "node:path";
import assert from "node:assert/strict";

process.umask(0o077);
const [fixture, baseline, web, portText] = process.argv.slice(2);
const session = resolve(fixture),
  source = resolve(baseline);
const port = Number(portText);
assert(Number.isInteger(port) && port > 1024 && port < 65536);
const json = (path) => JSON.parse(readFileSync(path, "utf8"));
const put = (path, data) =>
  writeFileSync(path, JSON.stringify(data), { flag: "wx" });
const hash = (data) => createHash("sha256").update(data).digest("hex");
const assets = session + "/workspace",
  profile = assets + "/profile";
mkdirSync(assets);
mkdirSync(profile);
mkdirSync(profile + "/invitations");

mkdirSync(session + "/desk.ready.tabs");
cpSync(resolve(web), assets + "/web", { recursive: true });
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const deployment = json(source + "/deployment.json");
const until = 2000000000000;
deployment.trust_roots = {
  fixture: {
    public_key: publicKey
      .export({ type: "spki", format: "der" })
      .subarray(-32)
      .toString("hex"),
    valid_until_unix_ms: until,
    revoked: false,
  },
};
const { operator, store } = deployment.identities;
deployment.identities = {
  operator: { ...operator, tenant: "acme" },
  store: { ...store, tenant: "acme" },
};
const principals = {};
const reviewers = ["bob", "carol", "dani", "erin", "fran"];
const grants = [
  "fs:workforce",
  "workforce:review:invoice",
  "workforce:review:onboarding",
];
for (const actor of reviewers) {
  deployment.identities[actor] = {
    actor,
    tenant: "acme",
    scopes: ["invoke:entry", "invoke:workforce", ...grants],
  };
  const code = randomBytes(32).toString("hex");
  writeFileSync(profile + "/invitations/" + actor, code, {
    flag: "wx",
    mode: 0o600,
  });
  principals[actor] = hash("Bearer " + code);
}
const routes = {};
const parents = {
  invoice: "5f7ccaf11ffc6d7e586fa77eb5042eba7b6fcf83962d141b33edd5b1b82416b6",
  onboarding:
    "ebd017c98147a6b0b56404fc802af05ae3045baf26d9110e6bf5285366902281",
};
const policies = {
  invoice: "65309e2f9c83ceaa0777b21cdae1d248aa695ca4e9d17edca03e00e288264180",
  onboarding:
    "f91523258274a359276f885b157e599bc8d8e9e883c0404f01701f93eaff69f6",
};
const parentScopes = new Set(["invoke:review"]);
const releases = Object.entries(parents).map(([name, sha256]) => {
  const base = session + "/" + name;
  const component = base + "/app/application.wasm";
  assert.equal(hash(readFileSync(component)), sha256);
  const permissions = json(base + "/app.json").capabilities.review.permissions;
  assert.deepEqual(permissions, [
    "fs:workforce",
    "workforce:start:" + policies[name],
    "invoke:workforce",
  ]);
  for (const grant of permissions) parentScopes.add(grant);
  const manifest = JSON.stringify({
    schema: 1,
    abi: "fastgentic:runtime/application@0.1.0",
    sha256,
    tenant: "acme",
    capability: "review",
    contract: "local.review@1",
    max_grants: permissions,
    valid_until_unix_ms: until,
  });
  const release = profile + "/" + name + ".signed.json";
  put(release, {
    key_id: "fixture",
    manifest,
    signature: sign(null, Buffer.from(manifest), privateKey).toString("hex"),
  });
  return { component, release };
});

routes.review = { ...releases[0], retained: releases.slice(1) };
deployment.identities.runner = {
  actor: "alice",
  tenant: "acme",
  scopes: [...parentScopes],
};
const provider = resolve(
  "target/pc15-guests/wasm32-wasip3/release/sqlite-provider.wasm",
);
const providerDigest =
  "36f39a2468fb0df78d5f1ee52169540003496984813c911f27c47461f95b41bb";
deployment.identities.store.scopes = [
  "invoke:execution-store",
  "execution-store.manage",
  "fs:execution-store",
];
deployment.execution_store.contract = "fastgentic.execution-store@1";
deployment.execution_store.policy_ref = "policy@1";
for (const name of ["entry", "execution-store", "workforce"]) {
  const isWork = name === "workforce";
  const route = structuredClone(
    deployment.routes[isWork ? "execution-store" : name],
  );
  const meta = JSON.parse(json(route.release).manifest);
  if (name === "execution-store") {
    route.component = provider;
    route.files[0].path = session + "/state";
    route.files[0].scope = "fs:execution-store";
    Object.assign(meta, {
      sha256: providerDigest,
      contract: deployment.execution_store.contract,
      max_grants: ["execution-store.manage", "fs:execution-store"],
    });
  }
  if (isWork) {
    route.component = provider;
    route.files[0].scope = "fs:workforce";
    route.files[0].path = session + "/people";
    Object.assign(meta, {
      sha256: providerDigest,
      max_grants: [
        ...grants,
        ...[...parentScopes].filter((s) => s.startsWith("workforce:start:")),
      ],
      capability: name,
      contract: "local.workforce@1",
    });
  }
  assert.equal(hash(readFileSync(route.component)), meta.sha256);
  const manifest = JSON.stringify({ ...meta, tenant: "acme" });
  route.release = profile + "/" + name + ".signed.json";
  put(route.release, {
    key_id: "fixture",
    manifest,
    signature: sign(null, Buffer.from(manifest), privateKey).toString("hex"),
  });
  routes[name] = route;
}
deployment.routes = routes;
// Bound the extra work of counting eligible tasks to the workforce provider.
deployment.infrastructure_fuel = {
  ...deployment.infrastructure_fuel,
  ...json(new URL("./team-limits.json", import.meta.url)),
};
deployment.resource_policy.infrastructure_routes.push("workforce");
put(profile + "/deployment.json", deployment);
put(profile + "/principals.json", principals);
put(profile + "/profile.json", {
  actor: "operator",
  workspace_deployment: "deployment.json",
  public: { "review.entry": ["entry", "review.entry@1"] },
  continuations: {
    runner: "runner",
    dedicated_timer_store: "execution-store",
    executions: Object.keys(parents),
  },
  workforce_review: ["workforce", "local.workforce@1", "fs:workforce"],
});
const config = session + "/config.json";
put(config, {
  kind: "workspace-http",
  profile: "profile",
  web: "web",
  libexec: "runtime",
  principals: "profile/principals.json",
  credentials: "profile/invitations",
});
put(session + "/launch.json", {
  schema_version: 1,
  session,
  assets,
  config,
  runtime: session,
  ports: { desk: port },
  service: "desk",
  ready_file: session + "/desk.ready.json",
});
