// Offline evidence check for the immutable PC-00 baseline. The Rust inventory
// owns classification. This report maps the prior RD decisions to PC owners.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { posix } from "node:path";
import { homedir } from "node:os";
import { createHash } from "node:crypto";
const read = (path) => readFileSync(path, "utf8");
const inv = JSON.parse(read(process.argv[2]));
const graph = JSON.parse(read("prs/dependency-graph.json"));
assert.equal(inv.commit, graph.baseline);
const items = new Map(graph.items.map((row) => [row.id, row]));
assert.equal(items.size, graph.items.length, "duplicate milestone ID");
assert.equal(items.size, 22);
assert(items.has("PC-15.5"));
const visited = new Set();
function visit(id, stack = new Set()) {
  assert(!stack.has(id), "cycle at " + id);
  if (visited.has(id)) return;
  const row = items.get(id);
  assert(row && existsSync("prs/" + row.brief), id);
  const brief = read("prs/" + row.brief);
  const declared = brief
    .split("\n")
    .find((line) => line.startsWith("**Depends on:"));
  assert.deepEqual(declared.match(/PC-\d\d(?:\.\d+)?/g) ?? [], row.depends_on);
  for (const dep of row.depends_on) visit(dep, new Set([...stack, id]));
  visited.add(id);
}
visit("PC-20");
assert.equal(visited.size, items.size);
const git = (...args) =>
  execFileSync("git", args, { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 });
const tree = git("ls-tree", "-r", "-z", inv.commit).split("\0").filter(Boolean);
const modes = new Map(
  tree.map((line) => [line.split("\t")[1], line.split(" ")[0]]),
);
assert.deepEqual(inv.files.map((f) => f.path).sort(), [...modes.keys()].sort());
const groups = {
  "demo-models": 15,
  "embedded-headless": 15,
  "embedded-react": 15,
  "embedded-react-native": 15,
  explorer: 19,
  federation: 12,
  "house-buying": 17,
  infrastructure: 15,
  invoice: 15,
  network: 16,
  onboarding: 15,
  parallel: 15,
  scenarios: 11,
  toy: 15,
  travel: 16,
};
function owner(path) {
  const [root, group, sub] = path.split("/");
  if (root === "examples") {
    if (!sub) return 13;
    assert(Object.hasOwn(groups, group), "unmapped example " + group);
    return groups[group];
  }
  if (path === "src/operations.rs") return 15; // includes init hello
  if (path.startsWith("sdk/")) return 12;
  if (path.endsWith("/flow-runtime.rs")) return 6;
  if (path.endsWith("/mcp-tool-runtime.rs")) return 12;
  if (path.endsWith("/knowledge-runtime.rs")) return 10;
  if (path.startsWith("scripts/inventory/")) return 0;
  if (path.startsWith("scripts/demos/")) return 13;
  if (root === "components")
    return (
      {
        ai: 8,
        human: 9,
        records: 7,
        toy: 15,
        jetstream: 3,
        identity: 4,
        "policy-index": 10,
        model: 8,
        "model-adapter": 8,
        postgres: 7,
        sqlite: 7,
        pmd: 12,
        attestation: 9,
      }[sub] ?? (group === "fixtures" ? 15 : 1)
    );
  if (root === "crates")
    return (
      {
        kernel: 14,
        host: 13,
        compiler: 13,
        distribution: 13,
        ingress: 12,
        contracts: 1,
      }[group] ?? 13
    );
  if (root === "wit" || root === "spikes") return 1;
  if (root === "schemas") return group.startsWith("json-render") ? 12 : 13;
  if (root === "src" || root === "cli") return 13;
  return 20;
}
const status = {
  keep: "keep/reuse",
  genericise: "migrate",
  replace_with_json: "migrate",
  test_only: "test-only",
  delete_after_parity: "retire-after-parity",
  justified_exception: "explicitly-retain-supported",
};
const out = "docs/evidence/pc00/";
function table(file, rows) {
  assert(rows.every((row) => row.length === rows[0].length));
  writeFileSync(
    out + file,
    rows
      .map((row) =>
        row.map((v) => String(v ?? "").replace(/[\t\n\r]/g, " ")).join("\t"),
      )
      .join("\n") + "\n",
  );
}
const counts = new Map();
const ledger = [
  [
    "path",
    "PC",
    "status",
    "mode",
    "language",
    "lines",
    "bytes",
    "purpose",
    "replacement",
    "evidence",
    "exit check",
  ],
];
for (const f of inv.files) {
  const id = "PC-" + String(owner(f.path)).padStart(2, "0");
  assert(items.has(id) && status[f.classification], f.path);
  ledger.push([
    f.path,
    id,
    status[f.classification],
    modes.get(f.path),
    f.language,
    f.lines,
    f.bytes,
    f.purpose,
    f.target,
    f.evidence,
    f.exit_criterion,
  ]);
  if (f.path.startsWith("examples/") && f.path.split("/").length > 2) {
    const group = f.path.split("/")[1];
    counts.set(group, (counts.get(group) ?? 0) + 1);
  }
}
assert.equal(counts.size, Object.keys(groups).length);
assert(
  git("show", inv.commit + ":src/operations.rs").includes(
    '"application_id":"hello"',
  ),
);
table("ledger.tsv", ledger);
// Record explicit tracked references without treating a missing literal as
// proof that a dynamically selected launcher, route or asset is unused.
const refs = [["caller", "referenced path"]];
const names = new Map();
for (const f of inv.files) {
  const name = f.path.split("/").at(-1);
  names.set(name, names.has(name) ? null : f.path);
}
const hits = git(
  "grep",
  "-I",
  "-n",
  "-E",
  "[[:alnum:]_-]+[.](mjs|sh|wasm|json|tsx?|rs|md|py|sql|wit|ps1|toml)",
  inv.commit,
  "--",
  ":!docs/evidence",
  ":!docs/inventory",
  ":!**/package-lock.json",
  ":!prs/done",
);
const pairs = new Set();
for (const line of hits.split("\n")) {
  const [, caller, , ...rest] = line.split(":");
  if (!caller) continue;
  for (const token of rest
    .join(":")
    .match(
      /[A-Za-z0-9_./-]+[.](?:mjs|sh|wasm|json|tsx?|rs|md|py|sql|wit|ps1|toml)\b/g,
    ) ?? []) {
    const relative = posix.normalize(posix.join(posix.dirname(caller), token));
    const target = modes.has(token)
      ? token
      : modes.has(relative)
        ? relative
        : names.get(token.split("/").at(-1));
    if (target && target !== caller) pairs.add(caller + "\t" + target);
  }
}
for (const pair of [...pairs].sort()) refs.push(pair.split("\t"));
table("references.tsv", refs);
const locks = new Map();
const registry =
  (process.env.CARGO_HOME ?? homedir() + "/.cargo") + "/registry";
const registries = existsSync(registry + "/src")
  ? readdirSync(registry + "/src").sort()
  : [];
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
function license(d) {
  if (d.manager === "npm") {
    if (!locks.has(d.lockfile))
      locks.set(
        d.lockfile,
        JSON.parse(git("show", inv.commit + ":" + d.lockfile)).packages,
      );
    const lock = locks.get(d.lockfile);
    const item = lock[d.locator];
    return [(item?.link ? lock[item.resolved] : item)?.license, "npm lock"];
  }
  if (d.origin === "local")
    return ["MIT", "repository LICENSE, check individual manifests"];
  for (const r of registries) {
    const key = d.name + "-" + d.version;
    const archive = registry + "/cache/" + r + "/" + key + ".crate";
    if (
      !d.checksum ||
      !existsSync(archive) ||
      sha(readFileSync(archive)) !== d.checksum
    )
      continue;
    const manifest = execFileSync(
      "tar",
      ["-xOf", archive, key + "/Cargo.toml"],
      { encoding: "utf8" },
    );
    return [manifest.match(/^license\s*=\s*"([^"]+)"/m)?.[1], "locked crate"];
  }
  return ["", "uncached or git"];
}
const deps = [
  ["lock", "locator", "manager", "name", "version", "declaration", "source"],
];
for (const d of inv.resolved_dependencies) {
  const [expression, source] = license(d);
  deps.push([
    d.lockfile,
    d.locator,
    d.manager,
    d.name,
    d.version,
    expression || "REVIEW",
    source,
  ]);
}
table("licenses.tsv", deps);
console.log({
  files: ledger.length - 1,
  groups: [...counts],
  dependencies: deps.length - 1,
  review: deps.filter((r) => r[5] === "REVIEW").length,
});
