// Disposable package only. Keep the signed source and installed cache immutable.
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
const [source, dest] = process.argv.slice(2);
mkdirSync(dest, { mode: 0o700 });
cpSync(source, dest, {
  recursive: true,
  filter(f) {
    const s = lstatSync(f);
    assert(s.isDirectory() || s.isFile());
    return true;
  },
});
const p = join(dest, "templates/project");
const read = (f) => JSON.parse(readFileSync(join(p, f)));
const write = (f, v) => writeFileSync(join(p, f), JSON.stringify(v));
const sorted = (v) =>
  Array.isArray(v)
    ? v.map(sorted)
    : v && typeof v === "object"
      ? Object.fromEntries(
          Object.keys(v)
            .sort()
            .map((k) => [k, sorted(v[k])]),
        )
      : v;
const hash = (b) => createHash("sha256").update(b).digest("hex");
const pin = (v) => hash(JSON.stringify(sorted(v)));
const profile = read("profile.json"),
  directory = profile.workforce_directory;
const deployment = read("deployment.json"),
  release = read("releases/workforce.json");
const tenant = deployment.identities[directory.activation.controller].tenant;
const grants = () => [pin(directory), pin([tenant, directory.activation])];
const before = grants();
for (const job of profile.continuations.activated) {
  const worker = directory.activation.workers.find(
    (w) => w.actor === job.runner,
  );
  assert.equal(worker.policy, pin(job));
  for (const { input, evidence } of job.starts) {
    const source = evidence.submission
      ? join(
          dest,
          "samples",
          job.runner === "buyer_service"
            ? "Buyer-contribution.pmd"
            : "Seller-fixtures.pmd",
        )
      : join(p, "publications", evidence.publication);
    const bytes = readFileSync(source);
    assert.equal(hash(bytes), evidence.publication);
    const prefix =
      input.prompt
        .split("\n")
        .slice(0, evidence.submission ? 1 : 2)
        .join("\n") + "\n";
    const body = Buffer.from(input.prompt.slice(prefix.length));
    const offset = bytes.indexOf(body);
    assert(body.length && offset >= 0 && offset === bytes.lastIndexOf(body));
    evidence.passage = {
      field: "prompt",
      offset,
      length: body.length,
      sha256: hash(body),
    };
    input.prompt = prefix;
  }
  worker.policy = pin(job);
}
const after = grants();
for (const scopes of [
  release.manifest.max_grants,
  ...Object.values(deployment.identities).map((i) => i.scopes),
]) {
  for (const [i, scope] of scopes.entries()) {
    const [provider, op, digest] = scope.split(":");
    if (
      provider !== "workforce" ||
      !["initialize", "activate", "watch", "observe"].includes(op)
    )
      continue;
    const n = op === "initialize" ? 0 : 1;
    assert.equal(digest, before[n]);
    scopes[i] = provider + ":" + op + ":" + after[n];
  }
}
write("profile.json", sorted(profile));
write("deployment.json", deployment);
write("releases/workforce.json", release);
