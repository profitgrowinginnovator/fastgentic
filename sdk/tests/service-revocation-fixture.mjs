// Fresh synthetic input only. The normal installation never grants directory
// changes to a participant. Sign this copy with the disposable test factory.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  cpSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";

const [source, destination] = process.argv.slice(2);
mkdirSync(destination, { mode: 0o700 });
cpSync(source, destination, {
  recursive: true,
  filter(path) {
    const entry = lstatSync(path);
    assert(entry.isDirectory() || entry.isFile());
    return true;
  },
});
const project = join(destination, "templates/project");
const edit = (path, update) => {
  const file = join(project, path);
  const data = JSON.parse(readFileSync(file));
  update(data);
  writeFileSync(file, JSON.stringify(data));
};
const change = {
  op: "revoke",
  subject: "18 Willow Avenue",
  worker: "buyer_service",
};
edit("deployment.json", ({ identities }) => {
  const { tenant, actor, scopes } = identities.estate_agent;
  assert.equal(actor, "estate_agent");
  assert.equal(tenant, identities.buyer_service.tenant);
  const pin = createHash("sha256")
    .update(JSON.stringify([tenant, actor, change]))
    .digest("hex");
  const grant = "workforce:change:" + pin;
  assert(!scopes.some((scope) => scope.startsWith("workforce:change:")));
  scopes.push(grant);
  edit("releases/workforce.json", ({ manifest }) => {
    assert.equal(manifest.capability, "workforce");
    manifest.max_grants.push(grant);
  });
});
