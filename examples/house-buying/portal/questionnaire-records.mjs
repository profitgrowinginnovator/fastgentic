import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "./record-installer.mjs";
export function installQuestionnaire(stage, rec) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE property_questionnaire (
case_id TEXT NOT NULL REFERENCES assignment(case_id), revision INTEGER NOT NULL CHECK(revision>0),
alterations TEXT NOT NULL CHECK(alterations IN ('yes','no','unknown')),
details TEXT NOT NULL CHECK(length(details) BETWEEN 1 AND 512),
PRIMARY KEY(case_id,revision)) STRICT;
`,
  );
  const outputs = ["case_id", "revision", "alterations", "details"];
  const install = recordInstaller(
    stage,
    rec,
    "property_questionnaire",
    "case_id",
    {
      case_id: "text",
      revision: "integer",
      alterations: "text",
      details: "text",
      accepted: "integer",
    },
  );
  install("read_questionnaire", ["case_id"], outputs, [
    [
      "read",
      `SELECT a.case_id,COALESCE(q.revision,0) revision,COALESCE(q.alterations,'') alterations,COALESCE(q.details,'') details FROM assignment a LEFT JOIN property_questionnaire q ON q.case_id=a.case_id WHERE a.case_id=?1 ORDER BY q.revision DESC LIMIT 1`,
    ],
  ]);
  install(
    "submit_questionnaire",
    outputs,
    [...outputs, "accepted"],
    [
      [
        "write",
        `INSERT INTO property_questionnaire SELECT a.case_id,?2+1,?3,?4 FROM assignment a WHERE a.case_id=?1 AND ?2=COALESCE((SELECT MAX(revision) FROM property_questionnaire WHERE case_id=a.case_id),0) AND ?3 IN ('yes','no','unknown') AND length(trim(?4)) BETWEEN 1 AND 512 ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT a.case_id,COALESCE(q.revision,0) revision,COALESCE(q.alterations,'') alterations,COALESCE(q.details,'') details,EXISTS(SELECT 1 FROM property_questionnaire h WHERE h.case_id=?1 AND h.revision=?2+1 AND h.alterations=?3 AND h.details=?4) accepted FROM assignment a LEFT JOIN property_questionnaire q ON q.case_id=a.case_id WHERE a.case_id=?1 ORDER BY q.revision DESC LIMIT 1`,
      ],
    ],
  );
}
