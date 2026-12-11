// Pin recipient receipt keys during initial provisioning, before either lawyer can authorise exchange.
import { createPublicKey } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { read, write } from "../travel/runtime.mjs";
export function pairReadiness(coordinator, buyerPublicKey, sellerPublicKey) {
  const path = join(coordinator, "legal-keys.json"),
    registry = read(path);
  const entries = Object.entries({
    buyer: buyerPublicKey,
    seller: sellerPublicKey,
  }).map(([r, file]) => [r, readFileSync(file, "utf8")]);
  const keys = [
    registry.buyer.publicKey,
    registry.seller.publicKey,
    ...entries.map(([, pem]) => pem),
  ].map((p) => createPublicKey(p));
  if (
    keys.some(
      (key, i) =>
        key.asymmetricKeyType !== "ed25519" ||
        keys.slice(0, i).some((k) => k.equals(key)),
    )
  )
    throw Error("Readiness requires independent firm and lawyer keys");
  if (registry.readiness)
    throw Error("Counterparty receipt keys already pinned");
  const db = new DatabaseSync(join(coordinator, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    if (
      !db
        .prepare(
          "SELECT 1 FROM sqlite_schema WHERE type='table' AND name='legal_lease'",
        )
        .get()
    )
      throw Error(
        "Prepare a federated coordinator before pairing readiness keys",
      );
    if (
      db
        .prepare(
          "SELECT 1 FROM shared_fact WHERE kind IN ('buyer_legal','seller_legal') UNION ALL SELECT 1 FROM completion_event LIMIT 1",
        )
        .get()
    )
      throw Error(
        "Cannot enable peer readiness after legal authority or completion",
      );
  } finally {
    db.close();
  }
  write(path, { ...registry, readiness: Object.fromEntries(entries) });
}
