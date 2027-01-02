import assert from "node:assert/strict";
import test from "node:test";
import {
  mkdtempSync,
  readFileSync,
  unlinkSync,
  rmdirSync,
  writeFileSync,
} from "node:fs";
import { verifyRetirements } from "../retirement-evidence.mjs";

const json = (name) => JSON.parse(readFileSync(name, "utf8"));
const reviews = json("docs/cleanup/retirement-reviews.json");
const { retired } = json("docs/evidence/pc15/migration.json");
const tracked = new Set([
  "scripts/check-house-migration.mjs",
  ...reviews.map((r) => r.evidence),
  ...retired.flatMap((r) => r.replacement),
]);
const check = (rows, files = tracked) =>
  verifyRetirements(files, retired, rows);

test("independent proof binds the replacement, recovery suite and compatibility decision", () => {
  assert.deepEqual(check(reviews), new Set([
    "scripts/check-house-migration.mjs",
    "scripts/check-coordinator-recovery.mjs",
    "scripts/check-seller-recovery.mjs",
  ]));
  const [first, ...rest] = reviews;
  assert.throws(() => check(rest), /Missing independent/);
  assert.throws(() => check([...reviews, first]), /Duplicate/);
  for (const patch of [
    { reviewer: " " + first.author },
    { sha256: "" },
    { suite: "unknown" },
    { compatibility: "changed" },
    { evidence: "missing" },
  ])
    assert.throws(() => check([{ ...first, ...patch }, ...rest]));
  const files = new Set(tracked);
  files.delete(retired.find((r) => r.path === first.path).replacement[0]);
  assert.throws(() => check(reviews, files));
});

test("reject restored statements, caller references, grants and queries", () => {
  const path = reviews[0].path;
  const id = path.split("/").pop().slice(0, -4);
  assert.throws(() => check(reviews, new Set([...tracked, path])), /Restored/);
  const dir = mkdtempSync(".retirement-");
  const caller = dir + "/caller.rs";
  try {
    for (const source of [
      path,
      "sql:" + id,
      'query("' + id + '")',
      'statement("' + id + '")',
    ]) {
      writeFileSync(caller, source);
      assert.throws(
        () => check(reviews, new Set([...tracked, caller])),
        /referenced by/,
      );
    }
  } finally {
    unlinkSync(caller);
    rmdirSync(dir);
  }
});
