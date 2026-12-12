// Reuse an actual completed buyer-firm proposal in a fresh, isolated coordinator.
import assert from "node:assert/strict";
import { createPrivateKey } from "node:crypto";
import { execFileSync } from "node:child_process";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { mkdirSync, readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { pair, transfer } from "./proposal-transfer.mjs";
import { browserDecision } from "./offer-browser-check.mjs";
import { advance, host, open } from "../coordinator/session.mjs";
const [buyer, execution, output, mode] = process.argv.slice(2);
if (!output || (mode && mode !== "--prepared"))
  throw Error(
    "Usage: node offer-integration-check.mjs BUYER_FIRM_DIR PROPOSAL_EXECUTION NEW_COORDINATOR_WORKSPACE [--prepared]",
  );
process.umask(0o077);
const work = resolve(output),
  dir = join(work, "coordinator");
if (mode !== "--prepared")
  for (const [script, arg] of [
    ["prepare.mjs", work],
    ["build.mjs", join(work, "web")],
  ])
    execFileSync(
      process.execPath,
      [fileURLToPath(new URL(script, import.meta.url)), arg],
      { stdio: "inherit", timeout: 300000 },
    );
const shots = join(work, "screenshots");
mkdirSync(shots, { recursive: true });
const created = await host(
  dir,
  "run",
  "estate_agent",
  "create_case",
  "coordinator.create_case@1",
  {
    case_id: "FG-CONV-001",
    title: "DEMO-0001",
    address: "18 Willow Avenue, fictional Surrey",
    price_pence: 62500000,
  },
);
assert.equal(created.status, "completed");
pair(buyer, dir);
const proposal = await transfer(buyer, dir, execution);
assert.deepEqual(await transfer(buyer, dir, execution), proposal);
const key = (role) =>
  createPrivateKey({
    key: readFileSync(join(work, "credentials", role + ".pk8")),
    type: "pkcs8",
    format: "der",
  });
const start = async () => advance(dir, await open(dir));
let state = await start();
assert.equal(
  (await browserDecision(work, "buyer", state, key("buyer"), "decline", shots))
    .status,
  "failed",
);
state = await start();
for (const role of ["buyer", "seller"])
  state = await browserDecision(work, role, state, key(role), "accept", shots);
assert.equal(state.status, "completed");
const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(
    db
      .prepare("SELECT count(*) n FROM case_event WHERE event='offer_accepted'")
      .get().n,
    1,
  );
  assert.equal(
    db.prepare("SELECT price_pence FROM offer WHERE status='accepted'").get()
      .price_pence,
    61500000,
  );
  console.log(
    "Transferred proposal",
    execution,
    "accepted once at £615,000",
    state.execution,
  );
} finally {
  db.close();
}
