// Only the private evidence collector can stage support. Separate people decide each finding.
import { createHash } from "node:crypto";
import {
  appendFileSync,
  unlinkSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "./record-installer.mjs";

export function installReviewSupport(stage, def) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE review_support(case_id TEXT,revision INTEGER,finding TEXT,attestation TEXT NOT NULL,summary TEXT NOT NULL,PRIMARY KEY(case_id,revision,finding)) STRICT;
`,
  );
  const key = ["case_id", "revision", "finding"];
  const fields = [...key, "attestation", "summary"];
  const route = recordInstaller(stage, def, "review_support", "case_id", {
    case_id: "text",
    revision: "integer",
    finding: "text",
    attestation: "text",
    summary: "text",
    version: "integer",
    digest: "text",
    document: "text",
    disposition: "text",
  });
  const current =
    "EXISTS(SELECT 1 FROM offer o WHERE o.case_id=?1 AND o.revision=?2 AND (o.status='accepted' OR EXISTS(SELECT 1 FROM funding_agreement a WHERE a.case_id=o.case_id AND a.revision=o.revision AND a.price_pence=o.price_pence)) AND NOT EXISTS(SELECT 1 FROM funding_agreement n WHERE n.case_id=o.case_id AND n.revision>o.revision))";
  const where = "case_id=?1 AND revision=?2 AND finding=?3 AND " + current;
  route("receive_support", fields, fields, [
    [
      "write",
      `INSERT INTO review_support SELECT ?1,?2,?3,?4,?5 WHERE ${current} AND EXISTS(SELECT 1 FROM review_requirement WHERE case_id=?1 AND finding=?3) AND length(?4)=64 AND ?4 NOT GLOB '*[^0-9a-f]*' AND length(?5) BETWEEN 1 AND 2048 ON CONFLICT DO NOTHING`,
    ],
    [
      "read",
      `SELECT * FROM review_support WHERE ${where} AND attestation=?4 AND summary=?5`,
    ],
  ]);
  for (const [action, gift] of [
    ["clear_finding", false],
    ["clear_gift", true],
  ]) {
    route(
      gift ? "read_gift_support" : "read_legal_support",
      key,
      [...fields, "version", "digest", "document", "disposition"],
      [
        [
          "read",
          `SELECT s.*,r.version,r.digest,r.document,CASE WHEN c.attestation IS NULL THEN 'requires_review' ELSE 'cleared' END disposition FROM (SELECT * FROM review_support WHERE ${where}) s JOIN review_requirement r USING(case_id,finding) LEFT JOIN review_clearance c ON c.case_id=s.case_id AND c.offer_revision=s.revision AND c.finding=r.finding AND c.version=r.version AND c.digest=r.digest WHERE s.finding ${gift ? "=" : "<>"} 'gifted_deposit'`,
        ],
      ],
    );
    const cap = def.capabilities[action];
    for (const statement of cap.config.statements) {
      const { id, mode } = statement;
      if (!/^attest_[a-f0-9]{48}$/.test(id))
        throw Error("Expected signed attestation");
      const path = join(stage, "statements", id + ".sql");
      const source = readFileSync(path, "utf8");
      const grant = (text) =>
        "attest_" +
        createHash("sha256")
          .update(JSON.stringify([action, text]))
          .digest("hex")
          .slice(0, 48);
      const index = cap.permissions.indexOf("sql:" + id);
      if (grant(source) !== id || index < 0)
        throw Error("Unexpected attestation binding");
      const original = source.trimEnd();
      const guard = ` AND EXISTS(SELECT 1 FROM review_support WHERE ${where} AND attestation=?6)`;
      const guarded =
        mode === "read"
          ? original + guard
          : original.replace(
              /ON CONFLICT DO NOTHING$/,
              guard + " ON CONFLICT DO NOTHING",
            );
      if (guarded === original) throw Error("Missing attestation guard");
      const sql = guarded + "\n";
      statement.id = grant(sql);
      cap.permissions[index] = "sql:" + statement.id;
      writeFileSync(join(stage, "statements", statement.id + ".sql"), sql, {
        flag: "wx",
        mode: 0o600,
      });
      unlinkSync(path);
    }
  }
}
