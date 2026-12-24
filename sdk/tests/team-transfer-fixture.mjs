// Synthetic fixture only. Stage unsigned inputs for a fresh session factory.
// The shipped demo, publication metadata, signatures and existing sessions stay untouched.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  cpSync,
  lstatSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

process.umask(0o077);
const [source, provider] = process.argv.slice(2);
const fixture = mkdtempSync(join(tmpdir(), "team-transfer-"));
const files = join(fixture, "files");
cpSync(source, files, {
  recursive: true,
  filter(path) {
    const entry = lstatSync(path);
    assert(entry.isFile() || entry.isDirectory());
    return true;
  },
});
const project = join(files, "templates/project");
const edit = (name, modify) => {
  const path = join(project, name + ".json");
  const value = JSON.parse(readFileSync(path));
  modify(value);
  writeFileSync(path, JSON.stringify(value));
};
const grant = "workforce:delegate:invoice";
edit("deployment", ({ identities }) => {
  assert.equal(identities.bob.actor, "bob");
  assert.equal(identities.carol.actor, "carol");
  identities.bob.scopes.push(grant);
});
edit("workforce.signed", ({ manifest }) => manifest.max_grants.push(grant));
if (process.argv.includes("--changes")) {
  // In this fixture two synthetic participants act only as trusted services.
  // Their release grants are bound to one reviewed change each.
  const profile = JSON.parse(readFileSync(join(project, "profile.json")));
  const { subject, document } = profile.continuations.starts.find(
    (s) => s.key === "onboarding",
  ).input;
  const changes = {
    erin: { op: "revoke", subject, worker: "bob" },
    fran: {
      op: "supersede",
      preview: "Updated statement requires a fresh check.",
      previous: document,
      subject,
      title: "Updated address check",
    },
  };
  for (const [actor, change] of Object.entries(changes)) {
    edit("deployment", ({ identities }) => {
      const identity = identities[actor];
      const pin = createHash("sha256")
        .update(JSON.stringify([identity.tenant, identity.actor, change]))
        .digest("hex");
      const scope = "workforce:change:" + pin;
      identity.scopes = ["invoke:workforce", "fs:workforce", scope];
      edit("workforce.signed", ({ manifest }) =>
        manifest.max_grants.push(scope),
      );
    });
  }
  writeFileSync(join(fixture, "changes.json"), JSON.stringify(changes), {
    flag: "wx",
  });
}
if (provider) {
  const bytes = readFileSync(provider);
  const digest = createHash("sha256").update(bytes).digest("hex");
  writeFileSync(join(project, "workforce.wasm"), bytes);
  for (const name of ["workforce", "execution-store"]) {
    edit(name + ".signed", ({ manifest }) => {
      assert.equal(manifest.capability, name);
      manifest.sha256 = digest;
    });
  }
}
console.log(fixture);
