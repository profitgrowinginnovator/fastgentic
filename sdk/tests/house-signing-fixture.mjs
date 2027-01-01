import plans from "./house-record-plan.cjs";
// Synthetic offline test only. Reuse signed releases, never the original data,
// actor grants, test invitations or private provider directories.
import { DatabaseSync } from "node:sqlite";
import { createHash, generateKeyPairSync } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import assert from "node:assert/strict";
const source = resolve(process.argv[2]);
const base = JSON.parse(readFileSync(source));
const read = (file) =>
  readFileSync(new URL("../../examples/house-buying/" + file, import.meta.url));
const app = JSON.parse(read("signing/application.json"));
const dir = mkdtempSync(join(tmpdir(), "signing-test-"));
const save = (name, data) =>
  writeFileSync(join(dir, name), data, { mode: 0o600, flag: "wx" });
const json = (name, data) => save(name, JSON.stringify(data));
const routes = {};
for (const name of [
  "sql",
  "state",
  "author_attest",
  "peer_attest",
  ...Object.keys(app.capabilities),
]) {
  const route = base.routes[name];
  assert.ok(route && !route.retained);
  const files = route.files.map(({ scope, guest_path, read_only }) => {
    assert.ok(
      ["/subjects", "/identity", "/data", "/statements"].includes(guest_path),
    );
    const path = join(dir, name + "-" + guest_path.slice(1));
    mkdirSync(path, { mode: 0o700 });
    return { scope, guest_path, read_only, path };
  });
  routes[name] = {
    files,
    infrastructure: route.infrastructure,
    component: resolve(dirname(source), route.component),
    release: resolve(dirname(source), route.release),
  };
}
const actors = { author: "buyer_conveyancer", peer: "seller_conveyancer" };
const identities = {
  store: {
    actor: "store",
    tenant: "local",
    scopes: ["invoke:state", "execution-store.manage", "fs:state"],
  },
};
const keys = {};
for (const [side, actor] of Object.entries(actors)) {
  const action = side === "author" ? "sign" : "countersign",
    cap = action + "_revision";
  identities[actor] = {
    actor,
    tenant: "local",
    scopes: [
      ...new Set([
        "invoke:signature_tasks",
        ...app.capabilities.signature_tasks.permissions,
        "invoke:" + cap,
        "deliver:" + action,
        ...app.capabilities[cap].permissions,
      ]),
    ],
  };
  const key = generateKeyPairSync("ed25519").privateKey.export({
    format: "jwk",
  });
  keys[side + "_key"] = Buffer.from(key.x, "base64url").toString("hex");
  save(side + "_attest-identity/seed", Buffer.from(key.d, "base64url"));
}
const db = new DatabaseSync(join(dir, "sql-data/business.sqlite"));
db.exec("PRAGMA foreign_keys=ON");
for (const name of [
  "coordinator/schema",
  "portfolio/membership",
  "signing/assignments",
])
  db.exec(plans.lookup(new URL("../../examples/house-buying/",import.meta.url),name));
db.exec("INSERT INTO sale VALUES('CASE-01','Fixture','Test address',100)");
for (const actor of Object.values(actors))
  db.prepare(
    "INSERT INTO matter_assignment(tenant,actor,case_id) VALUES ('local',?,'CASE-01')",
  ).run(actor);
for (const cap of Object.values(app.capabilities))
  for (const { id } of cap.config.statements ?? []) {
    assert.match(id, /^(signature|revision)_[a-z]+$/);
    save(
      "sql-statements/" + id + ".sql",
      plans.lookup(new URL("../../examples/house-buying/signing/",import.meta.url),"statements/"+id),
    );
  }
const expires_ms = Date.now() + 3540000;
const assignments = ["docx", "pmd"].map((format) => {
  const subject = {
    task: format + "-review-001",
    format,
    resource: "CASE-01",
    revision: 1,
    purpose: "Contract review",
  };
  for (const version of ["original", "reviewed"]) {
    const bytes = read(
      (format === "docx" ? "buyerlegal" : "signing") +
        "/documents/" +
        version +
        "." +
        format,
    );
    const hash = createHash("sha256").update(bytes).digest("hex");
    subject[version] = hash;
    for (const side of Object.keys(actors))
      save(side + "_attest-subjects/" + hash, bytes);
  }
  db.prepare(
    "INSERT INTO signature_assignment VALUES(?,?,?,?,?,?,?,?,?,?,?,0)",
  ).run(
    subject.task,
    "local",
    subject.resource,
    subject.revision,
    actors.author,
    actors.peer,
    subject.purpose,
    format,
    subject.original,
    subject.reviewed,
    expires_ms,
  );
  // Offline restart test begins after import. Browser tests exercise the actual upload.
  db.prepare("INSERT INTO revision_import VALUES(?,?,?)").run(
    subject.task,
    subject.reviewed,
    readFileSync(join(dir, "author_attest-subjects", subject.reviewed)).length,
  );
  return {
    subject,
    tenant: "local",
    ...actors,
    ...keys,
    recipient: "coordinator",
    expires_ms,
  };
});
db.close();
for (const side of Object.keys(actors))
  json(side + "_attest-identity/assignments.json", assignments);
json("public-signers.json", assignments);
const { execution_limits, execution_store, resource_policy, trust_roots } =
  base;
json("deployment.json", {
  execution_limits,
  execution_store,
  resource_policy,
  trust_roots,
  routes,
  identities,
});
console.log(dir);
