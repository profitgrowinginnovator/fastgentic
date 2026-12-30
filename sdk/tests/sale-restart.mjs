// Test-only readback against the installed synthetic sale fixture.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { checkEntry } from "./house-warmup.mjs";

const [root, stage] = process.argv.slice(2);
assert.ok(["before", "after"].includes(stage));
const { ports } = JSON.parse(
  readFileSync(join(root, "website-launch.json"), "utf8"),
);
assert.ok(Number.isInteger(ports.website));
await checkEntry(
  "http://127.0.0.1:" + ports.website,
  readFileSync(join(root, "credentials/website/buyer"), "utf8").trim(),
);
const db = new DatabaseSync(
  join(root, "workspace/project/sql/business.sqlite"),
  { readOnly: true },
);
try {
  const entry = db.prepare(
    "SELECT e.case_id, s.address FROM matter_workspace_entry e " +
      "JOIN matter_assignment a USING (tenant, actor, case_id) " +
      "JOIN sale s USING (case_id) WHERE e.tenant = 'local' AND e.actor = ? AND e.perspective = ?",
  );
  for (const actor of ["buyer", "seller"]) {
    const row = entry.get(actor, actor);
    assert.ok(
      row?.case_id === "CASE-01" && row.address === "18 Willow Avenue",
      "Unexpected participant sale assignment",
    );
  }
  console.log(
    "Verified signed fixture case and address",
    stage,
    "gateway restart",
  );
} finally {
  db.close();
}
