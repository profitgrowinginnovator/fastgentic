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
