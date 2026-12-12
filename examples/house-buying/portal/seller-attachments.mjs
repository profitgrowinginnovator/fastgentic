import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

export function installSellerAttachments(db, manifest) {
  db.exec("BEGIN IMMEDIATE");
  try {
    const existing = db.prepare(
      "SELECT data_hex FROM allowed_attachment WHERE document=?",
    );
    const insert = db.prepare(
      "INSERT INTO allowed_attachment(document,data_hex) VALUES(?,?)",
    );
    for (const [document, id] of [
      ["extension-certificate", "certificate"],
      ["covenant-consent", "covenant-consent"],
    ]) {
      const doc = manifest.find((d) => d.id === id);
      if (doc?.owner !== "seller-firm" || doc.path !== id + ".md")
        throw Error("Unknown seller attachment");
      const bytes = readFileSync(
        new URL("../knowledge/documents/" + doc.path, import.meta.url),
      );
      if (
        bytes.length === 0 ||
        bytes.length > 2048 ||
        createHash("sha256").update(bytes).digest("hex") !== doc.sha256
      )
        throw Error("Seller attachment does not match its manifest");
      const hex = bytes.toString("hex"),
        rows = existing.all(document);
      if (rows.length === 0) insert.run(document, hex);
      else if (rows.length !== 1 || rows[0].data_hex !== hex)
        throw Error(
          "Existing seller attachment differs from the approved fixture",
        );
    }
    db.exec("COMMIT");
  } catch (error) {
    db.exec("ROLLBACK");
    throw error;
  }
}
