// Focused qualification on a freshly prepared synthetic coordinator, before any offer revision.
import assert from "node:assert/strict";
import { createPrivateKey } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { host } from "../coordinator/session.mjs";
import { signInstruction } from "./instruction-browser-check.mjs";
import { onboard } from "../coordinator/instruction.mjs";
import { checkDates } from "./date-browser-check.mjs";

const [workspace, evidence] = process.argv.slice(2);
if (!workspace || !evidence)
  throw Error(
    "Usage: node date-integration-check.mjs FRESH_PREPARED_WORKSPACE NEW_SCREENSHOT_DIR",
  );
const work = resolve(workspace),
  dir = join(work, "coordinator"),
  case_id = "FG-CONV-001";
const run = (actor, route, input) =>
  host(dir, "run", actor, route, "coordinator." + route + "@1", input);
mkdirSync(evidence, { mode: 0o700 });
const intake = {
  case_id,
  title: "DEMO-0001",
  address: "18 Willow Avenue, fictional Surrey",
  price_pence: 62500000,
};
assert.notEqual(
  (
    await run("estate_agent", "create_case", {
      ...intake,
      case_id: "unassigned-sale",
    })
  ).status,
  "completed",
);
assert.equal(
  (await run("estate_agent", "create_case", intake)).status,
  "completed",
);
for (const [role, first, last] of [
  ["buyer", 30, 32],
  ["seller", 32, 35],
]) {
  const key = createPrivateKey({
    key: readFileSync(join(work, "credentials", role + ".pk8")),
    format: "der",
    type: "pkcs8",
  });
  const instruction = await signInstruction(work, role, first, last, key);
  await assert.rejects(
    onboard(dir, { ...instruction, latest: last + 1 }),
    /Denied instruction/,
  );
  assert.deepEqual(
    await onboard(dir, instruction),
    await onboard(dir, instruction),
  );
}
const terms = { case_id, revision: 1 };
assert.notEqual(
  (await run("coordinator", "set_date", { ...terms, due_day: 32 })).status,
  "completed",
);
assert.notEqual(
  (await run("buyer", "buyer_suggest_date", { ...terms, previous: 0, day: 29 }))
    .status,
  "completed",
);
await checkDates(work, evidence, 1);
assert.equal(
  (await run("coordinator", "set_date", { ...terms, due_day: 32 })).status,
  "completed",
);
console.log(
  "Signed coordinator denied unassigned intake, premature date agreement and out-of-window proposal",
);
