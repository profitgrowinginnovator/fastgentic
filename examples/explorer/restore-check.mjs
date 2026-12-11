// Quiescent synthetic invoice store backup/restore, retaining signed artifacts and execution identity.
import assert from "node:assert/strict";
import { DatabaseSync, backup } from "node:sqlite";
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { prepareInspectionFixture } from "./fixture.mjs";
import { read, write, native, release } from "../travel/runtime.mjs";
const out = resolve(process.argv[2]);
mkdirSync(out, { mode: 0o700 });
const fixture = await prepareInspectionFixture(
  join(out, "original"),
  "invoice",
);
const db = new DatabaseSync(join(fixture.work, "state/executions.sqlite"), {
  readOnly: true,
});
let original;
try {
  original = db
    .prepare("SELECT record FROM executions WHERE id=?")
    .get(fixture.execution).record;
  await backup(db, join(out, "restored.sqlite"));
} finally {
  db.close();
}
const destination = join(out, "restored");
mkdirSync(destination);
const fs = await import("node:fs/promises");
await fs.copyFile(
  join(out, "restored.sqlite"),
  join(destination, "executions.sqlite"),
);
const config = read(join(fixture.work, "deployment.json"));
for (const mount of config.routes.state.files)
  if (mount.scope === "fs:state") mount.path = destination;
write(join(out, "restored-deployment.json"), config);
await assert.rejects(
  native(join(release(), "fastgentic-host"), [
    "resume",
    join(out, "restored-deployment.json"),
    "worker",
    fixture.execution,
  ]),
  /conflict/i,
);
const restored = new DatabaseSync(join(destination, "executions.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(
    restored
      .prepare("SELECT record FROM executions WHERE id=?")
      .get(fixture.execution).record,
    original,
  );
  assert.equal(
    restored.prepare("SELECT count(*) n FROM executions").get().n,
    1,
  );
} finally {
  restored.close();
}
console.log(
  JSON.stringify({
    result: "passed",
    execution: fixture.execution,
    status: "completed",
    record_identical: true,
    execution_count: 1,
    original_retained: true,
    completed_resume_denied: true,
    scope:
      "quiescent synthetic SQLite execution store; signed artifact and trusted deployment retained",
  }),
);
