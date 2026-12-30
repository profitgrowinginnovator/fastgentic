// Qualification only. Compare the historical retirement ledger with tracked
// examples and the explicitly inspected source changes. Never write a baseline.
import { verifyRetirements } from "./retirement-evidence.mjs";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, existsSync, lstatSync } from "node:fs";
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
const seen = new Set();
let changes = 0;
const current = JSON.parse(read("docs/evidence/pc15/migration.json"));
const fixtures = new Set(current.compatibilityFixtures);
assert.equal(fixtures.size, 6);
for (const { path, prior, hash } of current.compatibilityReaders) {
  assert.ok(!known.has(path) && prior !== hash, path);
  known.set(path, { path, prior, hash, kind: "embedded SQL or driver" });
}
for (const { path, base, hash, reason } of current.packaging) {
  const prior = inventory.changed.find((entry) => entry.path === path);
  assert.ok(prior && prior.hash === base && base !== hash && reason, path);
  const reviewed = known.get(path);
  assert.ok(reviewed.hash === base || reviewed.hash === hash, path);
  known.set(path, { ...reviewed, hash });
}
const retired = new Map(current.retired.map((entry) => [entry.path, entry]));
assert.equal(retired.size, current.retired.length);
const retiredStatements = new Set();
for (const row of ledger) {
  const [path, prior, , kind] = row.split("\t");
  const removal = retired.get(path);
  if (removal) {
    if (kind === "statement") {
      assert.ok(path.endsWith(".sql"), path);
      retiredStatements.add(path);
    } else assert.equal(kind, "embedded SQL or driver");
    assert.equal(removal.base, prior);
    assert.ok(
      !seen.has(path) && !tracked.has(path) && removal.reason.trim(),
      path,
    );
    assert.ok(
      removal.replacement.length &&
        removal.replacement.every((p) => tracked.has(p)),
      path,
    );
    seen.add(path);
    retired.delete(path);
    continue;
  }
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
assert.equal(retired.size, 0);
assert.equal(seen.size, inventory.base);
assert.equal(changes, known.size);
const sql = [...tracked].filter(
  (p) => p.startsWith("examples/") && /\.sql$/i.test(p),
);
assert.deepEqual(
  sql.filter((p) => !seen.has(p)),
  [],
);
assert.equal(sql.length + retiredStatements.size, inventory.trackedSql);
for (const path of fixtures) {
  assert.ok(sql.includes(path) && !known.has(path) && group(path) === "PC-15", path);
}
console.log("Pinned SQL compatibility fixtures", fixtures.size);
for (const path of fixtures) console.log(" ", path);
const externalSql = [...tracked]
  .filter((path) => !path.startsWith("examples/") && /\.sql$/i.test(path))
  .map((path) => ({
    path,
    hash: createHash("sha256").update(readFileSync(path)).digest("hex"),
  }));
assert.deepEqual(
  externalSql,
  current.extraSql,
  "Review SQL outside examples, including provider and SDK fixture changes",
);
console.log("SQL files outside examples", externalSql.length);
console.log(
  "Historical ledger rows",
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
for (const path of sql) if (!fixtures.has(path)) buckets.get(group(path)).push(path);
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
const callers = read("docs/evidence/pc15/callers.tsv").trimEnd().split("\n");
assert.equal(callers.shift(), "path\tsha256\towner\tkind\tevidence");
const counts = new Map();
const removed = new Map(current.retiredCallers.map(r => [r.path, r]));
assert.equal(removed.size, current.retiredCallers.length);
for (const row of callers) {
  const [file, hash, owner, kind, evidence, ...extra] = row.split("\t");
  assert.ok(
    additional.delete(file) && !seen.has(file),
    "Reconcile candidate " + file,
  );
  assert.equal(extra.length, 0, file);
  assert.match(owner, /^PC-(15|16|17|19)$/, file);
  assert.match(kind, /^(metadata|probe|platform|packaging|migrate)$/, file);
  assert.ok(evidence?.trim(), file);
  if (removed.has(file)) {
    const r = removed.get(file);
    removed.delete(file);
    assert(kind === "migrate" && r.base === hash && !tracked.has(file) && !existsSync(file), file);
    assert(r.reviewer.trim() && r.replacement[r.evidence], file);
    for (const [input, pin] of Object.entries(r.replacement)) {
      assert(tracked.has(input) && lstatSync(input).isFile(), input);
      assert.equal(createHash("sha256").update(readFileSync(input)).digest("hex"), pin, input);
    }
    const report = read(r.evidence);
    assert(report.includes(file) && report.includes(r.reviewer), file);
    const stem = file.split("/").pop().replace(/\.rs$/, "");
    for (const path of tracked)
      if (/\.(?:rs|[cm]?[jt]sx?|toml|ya?ml|sh|py|json)$/.test(path) && !/^(docs|prs)\//.test(path))
        assert(!read(path).includes(stem), "Retired caller in " + path);
    counts.set("retired", (counts.get("retired") ?? 0) + 1);
    continue;
  }
  assert(tracked.has(file), file);
  assert.equal(
    createHash("sha256").update(readFileSync(file)).digest("hex"),
    hash,
    "Recheck caller " + file,
  );
  counts.set(kind, (counts.get(kind) ?? 0) + 1);
}
assert.equal(removed.size, 0);
assert.deepEqual([...additional], [], "Missing caller evidence");
for (const [pc, files] of buckets) {
  console.log(pc, files.length, "active SQL files");
  if (pc === "PC-15") for (const file of files) console.log(" ", file);
}
console.log(
  callers.length,
  "additional paths classified",
  Object.fromEntries(counts),
);

// Match exact grants in the same authoring directory. Capability names
// alone are ambiguous: settlement_open grants sql:settlement_check.
const bindings = new Map();
for (const path of tracked) {
  if (!path.startsWith("examples/house-buying/") || !path.endsWith(".json"))
    continue;
  const directory = path.slice(0, path.lastIndexOf("/"));
  const { capabilities = {} } = JSON.parse(read(path));
  for (const [name, capability] of Object.entries(capabilities)) {
    for (const grant of capability.permissions ?? []) {
      if (!grant.startsWith("sql:")) continue;
      const statement = directory + "/statements/" + grant.slice(4) + ".sql";
      if (!bindings.has(statement)) bindings.set(statement, []);
      bindings.get(statement).push(path + "#" + name);
    }
  }
}
const statements = buckets.get("PC-17").filter((p) => p.includes("/statements/"));
const portfolio = "examples/house-buying/portfolio/";
const probes = new Map([
  ["matter_detail", "workspace-entry-check.mjs"],
  ["matter_detail_sale", "settlement-check.mjs"],
  ["matter_detail_tasks", "document-publication-check.mjs"],
]);
for (const [name, file] of probes) {
  const source = read(portfolio + file);
  assert.ok(
    source.includes('source("./statements/' + name + '.sql")') ||
      source.includes('query("' + name + '")'),
    "Recheck portfolio probe " + file,
  );
}
for (const path of retiredStatements) {
  assert(!bindings.has(path), "Retired statement has an active grant " + path);
}
assert.deepEqual(
  statements.filter((path) => !bindings.has(path)).sort(),
  [...probes.keys()].map((name) => portfolio + "statements/" + name + ".sql").sort(),
  "Reconcile house-buying SQL permissions and dynamic callers before retirement",
);
if (process.argv.includes("--statement-callers")) {
  for (const path of statements.slice().sort()) {
    const id = path.split("/").at(-1).slice(0, -4);
    const callers = bindings.get(path) ??
      (probes.has(id) ? [portfolio + probes.get(id)] : ["dynamic discovery unresolved"]);
    console.log(path, callers.join(","));
  }
}
console.log("PC-17 statements with local SQL grants", statements.filter((p) => bindings.has(p)).length);

const suites = verifyRetirements(tracked, current.retired, JSON.parse(read("docs/cleanup/retirement-reviews.json")));
for (const runner of suites)
  execFileSync(process.execPath, [runner], { stdio: "inherit", timeout: 180000 });

execFileSync(process.execPath, ["scripts/check-coordinator-recovery.mjs"], {
  stdio: "inherit",
  timeout: 30000,
});
execFileSync(process.execPath, ["scripts/check-portfolio-upgrade.mjs"], {
  stdio: "inherit",
  timeout: 30000,
});

// Reconcile the original house ledger without maintaining a second copy.
// Historical discovery roots are evidence, not proof of a current caller.
if (process.argv.includes("--house-dispositions")) {
  const remaining = new Set(buckets.get("PC-17"));
  const decisions = new Map(current.retired.map(r => [r.path, r]));
  const rows = [];
  for (const row of ledger) {
    const [path, , , kind, , discovery] = row.split("\t");
    if (!path.endsWith(".sql") || group(path) !== "PC-17") continue;
    assert(kind === "statement" || kind === "schema", path);
    const retired = decisions.get(path);
    if (retired) {
      assert(retiredStatements.has(path));
      rows.push([path, "retired", retired.replacement.join(",")]);
      continue;
    }
    assert(remaining.delete(path), path);
    const grant = bindings.get(path);
    const probe = probes.get(path.split("/").pop().slice(0, -4));
    const caller = grant?.join(",") ?? (probe ? portfolio + probe : discovery);
    assert(caller?.trim(), path);
    rows.push([path, grant ? "grant" : probe ? "probe" : "historical-discovery", caller]);
  }
  assert.equal(remaining.size, 0);
  assert.equal(rows.length, 140, "Reconcile original PC-17 transfer");
  for (const row of rows) console.log(row.join("\t"));
}
