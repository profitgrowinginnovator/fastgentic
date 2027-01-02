// Synthetic publication only. Use an isolated source tree so the old plan
// and any concurrent package builds cannot observe the revised schema.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
const root = resolve(process.argv[2]);
mkdirSync(root, { mode: 0o700 });
for (const dir of ["sdk", "examples", "target"]) mkdirSync(join(root, dir));
for (const dir of ["sdk/tests", "examples/house-buying"])
  cpSync(dir, join(root, dir), { recursive: true });
for (const name of [
  "scripts",
  "LICENSE",
  "docs",
  "sdk/embed",
  "sdk/node_modules",
  "sdk/packages",
  "sdk/package.json",
  "sdk/package-lock.json",
  "target/webchat-providers",
])
  symlinkSync(resolve(name), join(root, name));
const file = join(root, "examples/house-buying/portfolio/record-plan.json");
const plan = JSON.parse(readFileSync(file));
const decisions = plan.migrations["offer-decisions"].find(
  (m) => m.table === "matter_offer_decision",
);
assert(!decisions.fields.some((f) => f.name === "policy_version"));
decisions.fields.unshift({
  name: "policy_version",
  type: "TEXT",
  rules: [{ required: true }, { default: { literal: "documents-v2" } }],
});
writeFileSync(file, JSON.stringify(plan));
execFileSync(
  process.execPath,
  ["sdk/tests/house-upgrade-fixture.mjs", "candidate"],
  {
    cwd: root,
    stdio: "inherit",
    env: { ...process.env, FASTGENTIC_TEST_SCHEMA_UPGRADE: "1" },
  },
);
