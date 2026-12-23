// Qualification only. Compare the historical retirement ledger with tracked
// examples and the explicitly inspected source changes. Never write a baseline.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { strict as assert } from "node:assert";

const read = (path) => readFileSync(path, "utf8");
const ledger = read("docs/evidence/pc07/legacy.tsv")
  .trimEnd()
  .split("\n")
  .slice(1);
const inventory = JSON.parse(read("docs/prototypes/pc15/inventory.json"));
const tracked = new Set(
  execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0"),
);
const known = new Map(inventory.changed.map((c) => [c.path, c]));
// Preserve the earlier reviewed snapshot. Later packaging changes must
// reference its exact digest and still belong to the original ledger.
const packaging = JSON.parse(read("docs/evidence/pc16/packaging.json"));
const historical = new Map(
  ledger.map((row) => {
    const [path, prior, , kind] = row.split("\t");
    return [path, { path, prior, kind, hash: prior }];
  }),
);
for (const { path, base, hash, reason } of packaging) {
  const previous = known.get(path) ?? historical.get(path);
  assert.ok(
    previous && reason && previous.hash === base && hash !== base,
    path,
  );
  known.set(path, { ...previous, hash });
}
const seen = new Set();
let changes = 0;
for (const row of ledger) {
  const [path, prior, , kind] = row.split("\t");
  assert.ok(
    !seen.has(path) && tracked.has(path),
    "Missing or duplicate ledger path " + path,
  );
  seen.add(path);
  const hash = createHash("sha256").update(readFileSync(path)).digest("hex");
  if (hash === prior) continue;
  changes++;
  assert.deepEqual(
    { path, kind, prior, hash },
    known.get(path),
    "Review migration delta for " + path,
  );
}
assert.equal(seen.size, inventory.base);
assert.equal(changes, known.size);
const sql = [...tracked].filter(
  (p) => p.startsWith("examples/") && p.endsWith(".sql"),
);
assert.deepEqual(
  sql.filter((p) => !seen.has(p)),
  [],
);
assert.equal(sql.length, inventory.trackedSql);
console.log(
  "Tracked ledger rows",
  seen.size,
  "standalone SQL",
  sql.length,
  "changed files",
  changes,
);

const buckets = new Map([
  ["PC-15", []],
  ["PC-16", []],
  ["PC-17", []],
]);
function group(path) {
  if (path.startsWith("examples/house-buying/")) return "PC-17";
  if (/^examples\/(network|travel)\//.test(path)) return "PC-16";
  return "PC-15";
}
for (const path of sql) buckets.get(group(path)).push(path);
const dispositions = read("docs/evidence/pc16/legacy.tsv")
  .trimEnd()
  .split("\n")
  .slice(1);
assert.deepEqual(
  dispositions.map((row) => row.split("\t")[0]).sort(),
  buckets.get("PC-16").slice().sort(),
);
for (const row of dispositions) {
  const [, callers, replacement, disposition, owner] = row.split("\t");
  assert.ok(callers && replacement && disposition && owner === "PC-16", row);
}
const additional = new Set(inventory.additionalCandidates);
assert.equal(additional.size, inventory.additionalCandidates.length);
for (const file of additional) {
  assert.ok(
    !seen.has(file) && tracked.has(file),
    "Reconcile candidate " + file,
  );
}
for (const [pc, files] of buckets) {
  console.log(pc, files.length, "SQL files");
  if (pc === "PC-15") for (const file of files) console.log(" ", file);
}
console.log(additional.size, "additional paths require caller review");
