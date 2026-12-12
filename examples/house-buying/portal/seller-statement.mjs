import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { recordInstaller } from "./record-installer.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";

const fields = ["case_id", "revision", "price", "redemption", "proceeds"];
export function installSellerStatement(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE seller_statement(case_id TEXT NOT NULL REFERENCES assignment(case_id),
 revision INTEGER NOT NULL CHECK(revision>0),price INTEGER NOT NULL CHECK(price>0),
 redemption INTEGER NOT NULL CHECK(redemption>=0),proceeds INTEGER NOT NULL CHECK(proceeds>=0 AND proceeds=price-redemption),
 PRIMARY KEY(case_id,revision)) STRICT;
`,
  );
  const route = recordInstaller(stage, records, "seller_statement", "case_id", {
    case_id: "text",
    revision: "integer",
    price: "integer",
    redemption: "integer",
    proceeds: "integer",
  });
  route("receive_statement", fields, fields, [
    [
      "write",
      "INSERT INTO seller_statement SELECT a.case_id,?2,?3,?4,?5 FROM assignment a WHERE a.case_id=?1 ON CONFLICT DO NOTHING",
    ],
    [
      "read",
      "SELECT * FROM seller_statement WHERE case_id=?1 AND revision=?2 AND price=?3 AND redemption=?4 AND proceeds=?5",
    ],
  ]);
  route("read_statement", ["case_id"], fields, [
    [
      "read",
      "SELECT a.case_id,COALESCE(s.revision,0) revision,COALESCE(s.price,0) price,COALESCE(s.redemption,0) redemption,COALESCE(s.proceeds,0) proceeds FROM assignment a LEFT JOIN seller_statement s USING(case_id) WHERE a.case_id=?1 ORDER BY s.revision DESC LIMIT 1",
    ],
  ]);
}

// The visitor operator can read both local stores. Send only the seller's figures.
export async function relaySellerStatement(root) {
  const seller = join(root, "seller/sellerfirm");
  const db = new DatabaseSync(
    join(root, "sale/coordinator/sql/business.sqlite"),
    { readOnly: true },
  );
  let row;
  try {
    row = db
      .prepare(
        "SELECT d.case_id,d.revision,d.price_pence price,s.redemption,s.proceeds FROM active_deal d JOIN settlement s USING(case_id,revision) WHERE d.case_id=?",
      )
      .get("FG-CONV-001");
  } finally {
    db.close();
  }
  if (!row) return;
  const destination = new DatabaseSync(join(seller, "sql/business.sqlite"), {
    readOnly: true,
  });
  let existing;
  try {
    existing = destination
      .prepare("SELECT * FROM seller_statement WHERE case_id=? AND revision=?")
      .get(row.case_id, row.revision);
  } finally {
    destination.close();
  }
  if (existing) {
    if (!fields.every((k) => row[k] === existing[k]))
      throw Error("Conflicting private settlement statement");
    return;
  }
  return invokeDelivery(
    seller,
    "sellerfirm",
    "settlement_delivery",
    "receive_statement",
    row,
  );
}
