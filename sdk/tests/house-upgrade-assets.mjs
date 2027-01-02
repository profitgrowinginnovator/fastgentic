// Check both complete file sets, including additions and removals.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

function inventory(root) {
  const hashes = {};
  for (const folder of ["templates/web", "services"]) {
    for (const name of readdirSync(join(root, folder)).sort()) {
      const file = join(folder, name);
      hashes[file] = createHash("sha256")
        .update(readFileSync(join(root, file)))
        .digest("hex");
    }
  }
  for (const file of [
    "templates/web/app.js",
    "templates/web/index.html",
    "services/website.json",
  ])
    assert.ok(hashes[file], "Missing " + file);
  return hashes;
}

const original = inventory(process.env.FASTGENTIC_PACKAGE);
assert.deepEqual(inventory(process.env.FASTGENTIC_NEXT_PACKAGE), original);
console.log("Unchanged shared web assets and service definitions", original);
