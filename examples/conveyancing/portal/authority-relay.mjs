import { originatingProposal } from "../coordinator/readiness-authority.mjs";
import { read } from "../../travel/runtime.mjs";
// The local operator pins verified firm evidence. A participant's upload cannot set this value.
import { existsSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { accept, dossier } from "../coordinator/legal-authority.mjs";
import { consentMessage } from "../coordinator/consent-message.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";
import { readHandoff } from "./handoff-file.mjs";
const caseId = "FG-CONV-001";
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
      ...(existsSync(join(dir, "legal-keys.json")) &&
      read(join(dir, "legal-keys.json")).readiness
        ? { proposal_id: originatingProposal(dir, caseId, revision) }
        : {}),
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

export function pinRequest(dir, role, revision, evidence) {
  const request = approvalRequest(dir, role, revision, evidence);
  const db = new DatabaseSync(join(dir, "firm-evidence.sqlite"));
  try {
    db.exec(
      "CREATE TABLE IF NOT EXISTS request(case_id TEXT,revision INTEGER,role TEXT,evidence TEXT NOT NULL,dossier TEXT NOT NULL, PRIMARY KEY(case_id,revision,role)) STRICT",
    );
    db.prepare(
      "INSERT INTO request VALUES(?,?,?,?,?) ON CONFLICT DO NOTHING",
    ).run(request.case_id, revision, role, evidence, request.dossier);
    const saved = db
      .prepare(
        "SELECT evidence,dossier FROM request WHERE case_id=? AND revision=? AND role=?",
      )
      .get(request.case_id, revision, role);
    if (saved.evidence !== evidence || saved.dossier !== request.dossier)
      throw Error("A different firm dossier is pinned for this revision");
    return request;
  } finally {
    db.close();
  }
}
export async function relayAuthority(root, role) {
  if (!["buyer", "seller"].includes(role))
    throw Error("Unknown legal authority");
  const v = readHandoff(
    join(root, "instructions", role + "-exchange-authority.json"),
  );
  if (v === undefined) return;
  if (
    v?.role !== role ||
    v.case_id !== "FG-CONV-001" ||
    !Number.isSafeInteger(v.revision)
  )
    throw Error("Mismatched authority");
  const dir = join(root, "sale/coordinator"),
    db = new DatabaseSync(join(dir, "firm-evidence.sqlite"), {
      readOnly: true,
    });
  let record;
  try {
    record = db
      .prepare(
        "SELECT evidence,dossier FROM request WHERE case_id=? AND revision=? AND role=?",
      )
      .get(v.case_id, v.revision, role);
  } finally {
    db.close();
  }
  if (!record || record.dossier !== v.dossier)
    throw Error("Unrecognised firm dossier");
  const path = join(dir, "legal-decisions.sqlite");
  if (existsSync(path)) {
    const journal = new DatabaseSync(path, { readOnly: true });
    try {
      const saved = journal
        .prepare("SELECT message,signature,receipt FROM decision WHERE event=?")
        .get(v.event);
      if (
        saved?.receipt &&
        saved.message === consentMessage(v) &&
        saved.signature === v.signature
      )
        return;
    } finally {
      journal.close();
    }
  }
  if (read(join(dir, "legal-keys.json")).readiness) {
    const ack = readHandoff(
      join(root, "instructions", role + "-peer-ack.json"),
    );
    if (!ack) return;
    v.peer_ack = ack;
  }
  return accept(dir, v, record.evidence, (actor, route, input) =>
    invokeDelivery(dir, "coordinator", actor, route, input),
  );
}
