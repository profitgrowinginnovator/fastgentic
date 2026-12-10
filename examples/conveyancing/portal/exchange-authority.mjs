// A local operator transfers signed legal decisions between independently held keys and the coordinator.
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { accept, dossier } from "../coordinator/legal-authority.mjs";
const caseId = "FG-CONV-001";
function load(file) {
  const bytes = readFileSync(file);
  if (bytes.length > 2048) throw Error("Oversized legal instruction");
  return JSON.parse(bytes);
}
export function approvalRequest(dir, role, revision, evidence) {
  if (
    !["buyer", "seller"].includes(role) ||
    !Number.isSafeInteger(revision) ||
    revision < 1 ||
    !/^[a-f0-9]{64}$/.test(evidence)
  )
    throw Error("Invalid firm evidence or revision");
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    const ledger = db
      .prepare(
        "SELECT s.*,c.due_day FROM active_deal d JOIN settlement s USING(case_id,revision) JOIN completion_calendar c USING(case_id,revision) WHERE d.case_id=? AND d.revision=?",
      )
      .get(caseId, revision);
    if (!ledger)
      throw Error(
        "The accepted revision requires a reconciled ledger and an agreed day",
      );
    return {
      role,
      actor: role + "-lawyer",
      audience: "coordinator",
      case_id: caseId,
      revision,
      due_day: ledger.due_day,
      dossier: dossier(caseId, revision, ledger.due_day, ledger, evidence),
    };
  } finally {
    db.close();
  }
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [action, dir, role, rev, evidence, file] = process.argv.slice(2);
  if (!file || !["request", "deliver"].includes(action))
    throw Error(
      "Usage: node exchange-authority.mjs request|deliver COORDINATOR_DIR buyer|seller REVISION VERIFIED_FIRM_EVIDENCE_SHA256 FILE",
    );
  const expected = approvalRequest(dir, role, Number(rev), evidence);
  if (action === "request")
    writeFileSync(file, JSON.stringify(expected), { flag: "wx", mode: 0o600 });
  else {
    const v = load(file);
    if (!Object.entries(expected).every(([k, val]) => v[k] === val))
      throw Error(
        "The signed authority does not match the current firm dossier",
      );
    console.log(await accept(dir, v, evidence));
  }
}
