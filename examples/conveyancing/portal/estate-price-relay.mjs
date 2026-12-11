// Mirror only the public offer terms into the appointed estate firm. Client signatures remain separate.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { invokeDelivery } from "./invoke-delivery.mjs";
function get(file, sql, ...args) {
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    return db.prepare(sql).get(...args);
  } finally {
    db.close();
  }
}
export async function estateCanCirculate(root) {
  const estate = join(root, "portfolio/estatefirm"),
    profile = JSON.parse(readFileSync(join(estate, "deployment.json")));
  // Previously signed estate profiles have no circulation action.
  if (!profile.routes.circulate_survey_offer) return true;
  const offer = get(
    join(root, "sale/coordinator/sql/business.sqlite"),
    "SELECT case_id,revision,price_pence,status FROM offer WHERE case_id=? AND revision>1 ORDER BY revision DESC LIMIT 1",
    "FG-CONV-001",
  );
  if (!offer) return true;
  const args = [offer.case_id, offer.revision, offer.price_pence],
    store = join(estate, "sql/business.sqlite");
  const existing = get(
    store,
    "SELECT status FROM offer WHERE case_id=? AND revision=? AND price_pence=?",
    ...args,
  );
  if (profile.identities.a2a_peer && !profile.identities.offer_delivery) {
    // The independent estate application owns its projection and its two client receipts.
    if (!existing) return false;
    return Boolean(
      get(
        store,
        "SELECT 1 FROM offer_circulation WHERE case_id=? AND revision=? AND price_pence=?",
        ...args,
      ),
    );
  }
  if (existing?.status !== offer.status) {
    const receipt = await invokeDelivery(
      estate,
      "estatefirm",
      "offer_delivery",
      "receive_survey_offer",
      offer,
    );
    if (!Object.entries(offer).every(([key, value]) => receipt[key] === value))
      throw Error("Estate price receipt differs from the coordinator offer");
  }
  return (
    offer.status !== "proposed" ||
    !!get(
      store,
      "SELECT 1 FROM offer_circulation WHERE case_id=? AND revision=? AND price_pence=?",
      ...args,
    )
  );
}
