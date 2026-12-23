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
mkdirSync(profile + "/history");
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
for (const name of ["entry", "execution-store", "workforce"]) {
  const isWork = name === "workforce";
  const route = structuredClone(
    deployment.routes[isWork ? "execution-store" : name],
  );
  const meta = JSON.parse(json(route.release).manifest);
  if (name !== "entry") route.files[0].path = profile + "/history";
  if (isWork) {
    route.component = resolve(
      "target/pc15-guests/wasm32-wasip3/release/sqlite-provider.wasm",
    );
    route.files[0].scope = "fs:workforce";
    route.files[0].path = session + "/people";
    Object.assign(meta, {
      sha256:
        "36f39a2468fb0df78d5f1ee52169540003496984813c911f27c47461f95b41bb",
      max_grants: grants,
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
deployment.resource_policy.infrastructure_routes.push("workforce");
put(profile + "/deployment.json", deployment);
put(profile + "/principals.json", principals);
put(profile + "/profile.json", {
  actor: "operator",
  workspace_deployment: "deployment.json",
  public: { "review.entry": ["entry", "review.entry@1"] },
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
