// Follow the completed five-role case review with the actual human funding and settlement decisions.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { relayFundingAgreement } from "./funding-agreement.mjs";
import { relaySellerStatement } from "./seller-statement.mjs";
import { checkDates } from "./date-browser-check.mjs";
if (!process.argv[2])
  throw Error(
    "Supply the visitor after the five-role case review and joint price acceptance",
  );
const root = resolve(process.argv[2]),
  funding = join(root, "funding"),
  sale = join(root, "sale"),
  advice = join(root, "advice");
const shots = join(sale, "screenshots");
mkdirSync(shots, { recursive: true });
async function run(script, ...args) {
  const proc = spawn(
    process.execPath,
    [fileURLToPath(new URL(script, import.meta.url)), ...args],
    { stdio: "inherit", timeout: 1200000 },
  );
  const [code, signal] = await once(proc, "exit");
  if (code !== 0) throw Error(script + " failed (" + (signal ?? code) + ")");
}
function query(path, sql, ...args) {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    return db.prepare(sql).get(...args);
  } finally {
    db.close();
  }
}
const caseId = "FG-CONV-001",
  ledger = join(sale, "coordinator/sql/business.sqlite");
assert.equal(
  query(
    ledger,
    "SELECT price_pence FROM active_deal WHERE case_id=? AND revision=2",
    caseId,
  )?.price_pence,
  61500000,
);
await relayFundingAgreement(root);
for (const dir of [funding, sale, advice])
  await run("build.mjs", join(dir, "web"));
await run("funding-source-check.mjs", funding, "--revised");
await run("advice-browser-check.mjs", advice);
const aml = query(
  join(advice, "buyer-firm/state/executions.sqlite"),
  `SELECT id FROM executions WHERE json_extract(record,'$.contract')='buyerfirmadvice.aml@1' AND json_extract(record,'$.actor')='buyer_firm' AND json_extract(record,'$.status')='completed' AND json_extract(json_extract(record,'$.output_json'),'$.status')='draft' ORDER BY rowid DESC LIMIT 1`,
);
assert.ok(aml?.id);
await run("collect-review-support.mjs", root, "2", aml.id);
await run("funding-review-check.mjs", funding, "--collected-revised");
await checkDates(sale, shots, 2, join(root, "web"));
await run("settlement-browser-check.mjs", sale, "--revised");
await relaySellerStatement(root);
await run("visitor-completion-check.mjs", root);
