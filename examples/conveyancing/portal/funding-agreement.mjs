// A coordinator receipt changes which offer the private funding workspace presents as current.
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { invokeDelivery } from "./invoke-delivery.mjs";
import { recordInstaller } from "./record-installer.mjs";

const fields = {
  case_id: "text",
  revision: "integer",
  price_pence: "integer",
  execution: "text",
};
const names = Object.keys(fields);
export function installFundingAgreement(stage, definition) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE funding_agreement(case_id TEXT NOT NULL, revision INTEGER NOT NULL, price_pence INTEGER NOT NULL,
execution TEXT NOT NULL UNIQUE, PRIMARY KEY(case_id,revision), FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)) STRICT;
`,
  );
  const add = recordInstaller(
    stage,
    definition,
    "funding_agreement",
    "case_id",
    { ...fields, status: "text" },
  );
  add("receive_agreement", names, names, [
    [
      "write",
      "INSERT INTO funding_agreement SELECT case_id,revision,price_pence,?4 FROM offer WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND status='proposed' AND length(?4) BETWEEN 8 AND 160 ON CONFLICT DO NOTHING",
    ],
    [
      "read",
      "SELECT case_id,revision,price_pence,execution FROM funding_agreement WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND execution=?4",
    ],
  ]);
  add(
    "current_funding_offer",
    ["case_id"],
    ["case_id", "revision", "price_pence", "status"],
    [
      [
        "read",
        "SELECT case_id,revision,price_pence,'accepted' status FROM offer WHERE case_id=?1 AND (status='accepted' OR EXISTS(SELECT 1 FROM funding_agreement a WHERE a.case_id=offer.case_id AND a.revision=offer.revision AND a.price_pence=offer.price_pence)) ORDER BY revision DESC LIMIT 1",
      ],
    ],
  );
}

export async function relayFundingAgreement(root) {
  const sale = join(root, "sale/coordinator"),
    firm = join(root, "funding/buyerfunding");
  const ledger = join(sale, "state/executions.sqlite");
  if (!existsSync(ledger)) return;
  const coordinator = new DatabaseSync(join(sale, "sql/business.sqlite"), {
    readOnly: true,
  });
  let offer;
  try {
    offer = coordinator
      .prepare(
        "SELECT case_id,revision,price_pence FROM active_deal WHERE case_id=? AND revision>1",
      )
      .get("FG-CONV-001");
  } finally {
    coordinator.close();
  }
  if (!offer) return;
  const profile = JSON.parse(readFileSync(join(sale, "deployment.json")));
  const release = profile.routes.agree.release;
  const pinned = JSON.parse(
    JSON.parse(readFileSync(resolve(sale, release))).manifest,
  ).sha256;
  const state = new DatabaseSync(ledger, { readOnly: true });
  let proof;
  try {
    proof = state
      .prepare(
        `SELECT id FROM executions WHERE json_extract(record,'$.contract')='coordinator.agree@1' AND json_extract(record,'$.route')='agree'
    AND json_extract(record,'$.status')='completed' AND json_extract(record,'$.application_digest')=?1 AND json_extract(record,'$.actor')=?2 AND json_extract(record,'$.tenant')=?3
    AND json_extract(json_extract(record,'$.output_json'),'$.case_id')=?4 AND json_extract(json_extract(record,'$.output_json'),'$.revision')=?5 AND json_extract(json_extract(record,'$.output_json'),'$.price_pence')=?6 LIMIT 1`,
      )
      .get(
        pinned,
        profile.identities.engine.actor,
        profile.identities.engine.tenant,
        offer.case_id,
        offer.revision,
        offer.price_pence,
      );
  } finally {
    state.close();
  }
  if (!proof) return;
  const destination = new DatabaseSync(join(firm, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    const saved = destination
      .prepare(
        "SELECT price_pence,execution FROM funding_agreement WHERE case_id=? AND revision=?",
      )
      .get(offer.case_id, offer.revision);
    if (saved) {
      if (
        saved.price_pence !== offer.price_pence ||
        saved.execution !== proof.id
      )
        throw Error("Conflicting funding agreement receipt");
      return;
    }
  } finally {
    destination.close();
  }
  return invokeDelivery(
    firm,
    "buyerfunding",
    "agreement_delivery",
    "receive_agreement",
    { ...offer, execution: proof.id },
  );
}
