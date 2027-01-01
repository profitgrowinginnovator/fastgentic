import plans from "../../../sdk/tests/house-record-plan.cjs";
// Provision the allowed fixture digests and the private funding provider’s read-only SQL statements.
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";

export function installFundingSources(stage) {
  const base = new URL("../knowledge/documents/", import.meta.url);
  const manifest = JSON.parse(readFileSync(new URL("index.json", base)));
  const rows = [];
  for (const [revision, price, savings] of [
    [1, 62500000, 10000000],
    [2, 61500000, 9000000],
  ]) {
    for (const [source, amount] of [
      ["mortgage", 50000000],
      ["savings", savings],
      ["gift", 2500000],
    ]) {
      const id =
        revision === 2 && source !== "gift" ? source + "-revised" : source;
      const doc = manifest.find((item) => item.id === id);
      const bytes = readFileSync(new URL(doc.path, base));
      const hash = createHash("sha256").update(bytes).digest("hex");
      if (
        hash !== doc.sha256 ||
        !doc.acl.includes("buyer-firm") ||
        bytes.length > 2048
      )
        throw Error("Unverified funding fixture: " + id);
      rows.push(
        `('FG-CONV-001',${revision},${price},'${source}',${amount},'${hash}')`,
      );
    }
  }
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE funding_source_document(case_id TEXT NOT NULL, revision INTEGER NOT NULL, price_pence INTEGER NOT NULL,source TEXT NOT NULL,amount_pence INTEGER NOT NULL,digest TEXT NOT NULL,PRIMARY KEY(case_id,revision,source)) STRICT;
INSERT INTO funding_source_document VALUES ${rows.join(",")};
`,
  );
  const check = `EXISTS(SELECT 1 FROM funding_source_document d JOIN offer o USING(case_id,revision,price_pence)
  WHERE d.case_id=?1 AND d.revision=?2 AND d.source=?3 AND d.amount_pence=?4 AND d.digest=?5
  AND (o.status='accepted' OR EXISTS(SELECT 1 FROM funding_agreement a WHERE a.case_id=d.case_id AND a.revision=d.revision AND a.price_pence=d.price_pence))
  AND NOT EXISTS(SELECT 1 FROM funding_agreement newer WHERE newer.case_id=d.case_id AND newer.revision>d.revision))`;
  writeFileSync(
    join(stage,  "statements", plans.load(new URL("../buyerfunding/",import.meta.url)).operations.get("confirm_source_apply").id+".sql"),
    `INSERT INTO funding_evidence(case_id,revision,source,amount_pence,evidence) SELECT ?1,?2,?3,?4,?5 WHERE ${check}
  ON CONFLICT(case_id,revision,source) DO UPDATE SET evidence=excluded.evidence WHERE funding_evidence.amount_pence=excluded.amount_pence AND funding_evidence.evidence IS NULL`,
  );
  writeFileSync(
    join(stage,  "statements", plans.load(new URL("../buyerfunding/",import.meta.url)).operations.get("confirm_source_receipt").id+".sql"),
    `SELECT case_id,revision,source,amount_pence,evidence FROM funding_evidence WHERE case_id=?1 AND revision=?2 AND source=?3 AND amount_pence=?4 AND evidence=?5 AND ${check}`,
  );
}
