// Inspect only a stopped synthetic gateway. No decisions or mobile secrets are copied.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
const [root, phase] = process.argv.slice(2);
assert(["waiting", "completed"].includes(phase));
const project = join(root, "session/workspace/project");
const checkpoint = JSON.parse(readFileSync(join(root, "pending-price.json")));
const journal = new DatabaseSync(join(project, "state/executions.sqlite"), {
  readOnly: true,
});
try {
  const row = journal
    .prepare(
      "SELECT status,revision,json_extract(record,'$.application_digest') AS digest FROM executions WHERE id=? AND tenant='local' AND json_extract(record,'$.actor')='buyer' AND json_extract(record,'$.capability')='price_review'",
    )
    .get(checkpoint.execution);
  assert.equal(row?.digest, checkpoint.digest);
  assert.equal(row?.status, phase === "waiting" ? "Waiting" : "Completed");
  if (phase === "waiting") assert.equal(row.revision, checkpoint.revision);
  else assert(row.revision > checkpoint.revision);
  console.log("Original offer execution", phase, "revision", row.revision);
} finally {
  journal.close();
}
