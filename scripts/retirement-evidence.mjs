// Never execute commands from a disposition file. Each suite is selected in
// reviewed code and runs once even when it covers several retired statements.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, lstatSync, existsSync } from "node:fs";
import { basename } from "node:path";

const digest = (data) => createHash("sha256").update(data).digest("hex");
const suites = new Map([
  [
    "seller-recovery",
    ["examples/house-buying/sellerfirm/", "scripts/check-seller-recovery.mjs"],
  ],
  [
    "coordinator-recovery",
    [
      "examples/house-buying/coordinator/",
      "scripts/check-coordinator-recovery.mjs",
    ],
  ],
  [
    "house-recovery",
    ["examples/house-buying/", "scripts/check-house-migration.mjs"],
  ],
]);

export function verifyRetirements(tracked, removals, reviews) {
  const pending = new Map(reviews.map((r) => [r.path, r]));
  assert.equal(pending.size, reviews.length, "Duplicate retirement review");
  const required = new Set();
  const rules = [];
  for (const removal of removals) {
    const { path, replacement } = removal;
    if (!path.endsWith(".sql")) continue;
    assert(
      !tracked.has(path) && !existsSync(path),
      "Restored retirement " + path,
    );
    const review = pending.get(path);
    assert(
      review && pending.delete(path),
      "Missing independent review " + path,
    );
    const { reviewer, author, evidence, compatibility, suite, sha256 } = review;
    assert(
      reviewer?.trim() &&
        author?.trim() &&
        reviewer.trim().toLowerCase() !== author.trim().toLowerCase() &&
        compatibility?.trim(),
      path,
    );
    const [scope, runner] = suites.get(suite) ?? [];
    assert(
      scope && path.startsWith(scope),
      "Missing applicable recovery suite " + path,
    );
    const inputs = [...replacement, runner, evidence];
    assert(replacement.length && new Set(inputs).size === inputs.length, path);
    for (const file of inputs)
      assert(
        tracked.has(file) && lstatSync(file).isFile() && lstatSync(file).size,
        file,
      );
    const report = readFileSync(evidence, "utf8");
    assert(
      report.includes(path) &&
        report.includes(reviewer) &&
        report.includes(runner),
      path,
    );
    const proof = [
      removal,
      author,
      reviewer,
      compatibility,
      suite,
      inputs.map((file) => [file, digest(readFileSync(file))]),
    ];
    assert.equal(
      digest(JSON.stringify(proof)),
      sha256,
      "Re-review retirement " + path,
    );
    required.add(runner);
    const file = basename(path);
    const id = file.slice(0, -4).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    rules.push({
      path,
      file: file === "schema.sql" ? path : file,
      uses:
        file === "schema.sql"
          ? new RegExp(
              "(?:^|[\"'\\x60/])" +
                path
                  .slice("examples/house-buying/".length)
                  .replaceAll(".", "\\."),
            )
          : new RegExp(
              "(?:sql:" +
                id +
                "(?![\\w-])|(?:query|statement)\\s*\\(\\s*[\"'\\x60]" +
                id +
                "[\"'\\x60])",
            ),
    });
  }
  assert.equal(pending.size, 0, "Review does not correspond to a retirement");
  for (const caller of tracked) {
    if (
      /^(docs\/(evidence|inventory|cleanup)|prs\/done)\//.test(caller) ||
      !/\.(?:[cm]?[jt]sx?|rs|sql|py|json|ya?ml|sh|toml|ps1)$/i.test(caller)
    )
      continue;
    const body = readFileSync(caller, "utf8");
    // This immutable discovery manifest records three original knowledge paths.
    if (caller === "docs/prototypes/pc15/inventory.json") {
      assert.equal(
        digest(body),
        "06442ac2d26b0c20451a1b134b71e6693b294c75fc9c2e9c945ff76ccaeed075",
      );
      continue;
    }
    for (const { path, file, uses } of rules)
      assert(
        !body.includes(file) && !uses.test(body),
        "Retired statement " + path + " referenced by " + caller,
      );
  }
  return required;
}
