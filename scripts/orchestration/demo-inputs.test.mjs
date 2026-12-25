import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { declaredModels } from "../../examples/models.mjs";

const demos = JSON.parse(readFileSync("scripts/demos/catalog.json")).demos;

test("each delivery downloads exactly its declared pinned models", () => {
  const selected = id => declaredModels([demos.find(row => row.id === id).manifest]);
  assert.deepEqual(demos.map(({id}) => id).sort(), ["house-buying", "house-buying-assisted", "review-desk", "shared-inbox"]);
  assert.ok(demos.every(row => row.builder.script === "scripts/demos/webchat.mjs"));
  assert.deepEqual(selected("house-buying-assisted"), ["gemma3/latest"]);
  assert.deepEqual(selected("house-buying"), []);
  assert.deepEqual(selected("review-desk"), []);
  assert.deepEqual(selected("shared-inbox"), []);
  assert.deepEqual(declaredModels(demos.map(row => row.manifest)).sort(),
    ["gemma3/latest"]);
});

test("missing declarations and unexpected model digests fail before network access", t => {
  const dir = mkdtempSync(join(tmpdir(), "fg-model-inputs-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const path = join(dir, "demo.json");
  writeFileSync(path, "{}");
  assert.throws(() => declaredModels([path]), /Missing model declarations/);
  writeFileSync(path, JSON.stringify({ models: [{ name: "gemma3:latest", sha256: "0".repeat(64) }] }));
  assert.throws(() => declaredModels([path]), /Unknown model name or digest/);
});

test("demo signing credentials belong only to the release environment", () => {
  const workflow = name => readFileSync(`.github/workflows/${name}.yml`, "utf8");
  const caller = workflow("example");
  const [unprivileged, seal, publish] = caller.split(/^  demo-(?:receipts|publications):$/m);
  assert.doesNotMatch(unprivileged, /secrets:\s*inherit|MINISIGN_SECRET_KEY|FASTGENTIC_QUALIFICATION_APP_KEY|environment: release/);
  assert.match(seal, /needs\.demo-qualification\.result == 'success'/);
  assert.match(seal, /needs\.demo-build\.outputs\.cache_key/);
  assert.doesNotMatch(seal, /FASTGENTIC_RIG_API_KEY/);
  assert.match(publish, /needs\.demo-receipts\.result == 'success'/);
  assert.match(publish, /needs\.select\.outputs\.rig == 'true' && secrets\.FASTGENTIC_RIG_API_KEY/);
  for (const [job, permission] of [[seal, "read"], [publish, "write"]]) {
    assert.match(job, /github\.ref == 'refs\/heads\/main'/);
    assert.doesNotMatch(job, /^    uses:|secrets:\s*inherit/m);
    assert.match(job, /^    environment: release$/m);
    assert.ok(job.indexOf("HAS_SIGNER:") < job.indexOf("actions/checkout@"));
    assert.match(job, /HAS_SIGNER: \$\{\{ secrets\.MINISIGN_SECRET_KEY != ''/);
    assert.match(job, /HAS_DESTINATION: \$\{\{ inputs\.independent_commit == '' \|\|/);
    assert.match(job, /MINISIGN_SECRET_KEY: \$\{\{ secrets\.MINISIGN_SECRET_KEY \}\}/);
    assert.match(job, /private-key: \$\{\{ secrets\.FASTGENTIC_QUALIFICATION_APP_KEY \}\}/);
    assert.match(job, /repositories: fastgentic-demo-qualification\n/);
    assert.match(job, new RegExp(`permission-contents: ${permission}$`, "m"));
  }
});
