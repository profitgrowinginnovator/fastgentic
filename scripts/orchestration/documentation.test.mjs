import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { installedChecks, checks, changes, document, workspaceChecks } from "./documentation.mjs";
import { readFileSync } from "node:fs";

test("workspace PR checks select each active demo independently", () => {
  const catalog = JSON.parse(readFileSync("scripts/demos/catalog.json")).demos;
  const queue = (...files) => workspaceChecks(files, catalog);
  assert.deepEqual(queue("examples/network/decisions.json"), ["network"]);
  assert.deepEqual(queue("examples/travel/webchat.json"), ["travel"]);
  assert.deepEqual(queue("examples/network/workspace.json", "examples/travel/demo.json"), ["network", "travel"]);
  assert.deepEqual(queue("sdk/embed/workspace.tsx"), ["network", "travel"]);
  assert.deepEqual(queue("scripts/demos/check-workspace.mjs"), ["network", "travel"]);
  assert.deepEqual(queue("README.md", "docs/demos/screens/travel-queue-mobile-light.png"), []);
  assert.deepEqual(queue("examples/travel/centre/app.js", "examples/invoice/demo.json", "examples/network/profile.json"), []);
  assert.deepEqual(queue("Cargo.toml", "src/operations/demo.rs"), []);
});

test("Markdown, screenshots and executable inputs", () => {
  for (const file of ["README.md", "examples/travel/README.md", "docs/demos/run.md", "docs/images/screen.png"]) {
    assert(document(file), file);
  }
  for (const file of ["docs/input.json", "docs/../unsafe.md", "a\nfile.md", "src/lib.rs", "docs/run.sh", "examples/test.png"]) {
    assert(!document(file), file);
  }
});

test("real git diffs retain deleted code even after a rename to Markdown", t => {
  const dir = mkdtempSync(join(tmpdir(), "fg-docs-"));
  const previous = process.cwd();
  t.after(() => { process.chdir(previous); rmSync(dir, {recursive:true,force:true}); });
  process.chdir(dir);
  const git = (...args) => execFileSync("git", ["-c","user.name=Fixture","-c","user.email=test@example.invalid",
    "-c","commit.gpgSign=false","-c","core.hooksPath=/dev/null", ...args], {encoding:"utf8"}).trim();
  const commit = () => {
    git("add", "--all");
    git("commit","-qm","fixture");
    return git("rev-parse","HEAD");
  };
  git("init","-q");
  writeFileSync("code.rs","fn main() {}");
  const first = commit();
  mkdirSync("docs");
  writeFileSync("README.md", "Installation");
  for (let i=0;i<320;i++) writeFileSync("docs/" + i + ".md", "Example");
  const second = commit();
  assert.equal(changes(first).length,321);
  assert(changes(first).every(document));
  assert.deepEqual(changes(second),[]);
  assert.deepEqual(changes("main"),[]);
  renameSync("code.rs","docs/code.md");
  commit();
  assert(!changes(first).every(document));
  assert.deepEqual(changes(second).sort(),["code.rs","docs/code.md"]);
});

test("select relevant PR checks and fail closed on unknown comparisons", () => {
  const selected = files => Object.entries(checks(files)).filter(([,v]) => v).map(([k])=>k);
  assert.deepEqual(selected(["README.md"]),[]);
  assert.deepEqual(selected(["examples/review-desk/demo.json"]),[]);
  assert.deepEqual(selected(["sdk/packages/react-native/src/app.tsx"]),["sdk"]);
  assert.deepEqual(selected(["src/operations/cloud.rs"]),["rust"]);
  assert.deepEqual(selected(["src/operations/values.rs"]),["rust","rig"]);
  assert(checks(["examples/travel/mcp/package-lock.json"]).audit);
  assert(checks(["scripts/inventory/ci-impact.rs"]).planner);
  assert(checks(["scripts/inventory/archive-text.rs"]).planner);
  for (const file of ["travel/history-import", "travel/history-archive", "house-buying/coordinator/records", "house-buying/portfolio/workspace"]) {
    assert.deepEqual(selected(["examples/" + file + ".json"]), ["rust"]);
  }
  assert.deepEqual(selected(["examples/travel/demo.json"]), []);
  assert(checks(["src/operations/demo/rig.rs"]).rig);
  for(const files of [[],["Cargo.toml"],["unknown"],["examples/invalid\nfile.json"]]) {
    assert(Object.values(checks(files)).every(Boolean));
  }
});

test("installed journeys reuse the complete diff and retain shared coverage", () => {
  const demos = JSON.parse(readFileSync("scripts/demos/catalog.json")).demos;
  const plan = (...paths) => installedChecks(paths, demos);
  assert.deepEqual(plan("examples/network/decisions.json"), { build: true, selected: ["network"] });
  assert.deepEqual(plan("examples/travel/webchat.json"), { build: true, selected: ["travel"] });
  assert.deepEqual(plan("examples/house-buying-assisted/simulation.json"), { build: true, selected: [] });
  assert.deepEqual(plan("docs/cli.md"), { build: false, selected: [] });
  for (const paths of [[], ["examples/travel/runtime.mjs"], ["scripts/demos/webchat-browser.mjs"], ["sdk/tests/journal-revocation.mjs"],
      ["examples/network/decisions.json", "examples/travel/webchat.json"]])
    assert.deepEqual(plan(...paths), { build: true, selected: ["network","travel"] });
});
