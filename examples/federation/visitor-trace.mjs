// Qualification-only inspection. Emit aggregate counts; keep each firm's private records local.
import assert from "node:assert/strict";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { read } from "../travel/runtime.mjs";
import { verifyAcknowledgement } from "../house-buying/coordinator/readiness-authority.mjs";
import { query } from "./price-delivery.mjs";
export function verifyVisitorTrace(root) {
  const coordinator = join(root, "sale/coordinator"),
    registry = read(join(coordinator, "legal-keys.json"));
  const db = (dir) => join(dir, "sql/business.sqlite");
  const source = query(
    db(coordinator),
    "SELECT case_id,revision,proposal_id,price_pence FROM peer_offer_source JOIN active_deal USING(case_id,revision,price_pence)",
  );
  assert.ok(source);
  const estate = db(join(root, "portfolio/estatefirm"));
  const terms = [source.case_id, source.revision, source.proposal_id];
  const acknowledged = query(
    estate,
    "SELECT COUNT(DISTINCT phase) n,MIN(day) day FROM peer_milestone WHERE case_id=? AND revision=? AND proposal_id=? AND price_pence=?",
    ...terms,
    source.price_pence,
  );
  assert.equal(acknowledged.n, 2);
  for (const role of ["buyer", "seller"]) {
    const peer = role === "buyer" ? "seller" : "buyer",
      office = peer === "buyer" ? "funding/buyerfunding" : "seller/sellerfirm";
    const v = read(
      join(root, "instructions", role + "-exchange-authority.json"),
    );
    v.peer_ack = read(join(root, "instructions", role + "-peer-ack.json"));
    verifyAcknowledgement(
      v,
      source.proposal_id,
      registry[role].publicKey,
      registry.readiness[peer],
    );
    const msg = JSON.parse(v.peer_readiness.document);
    assert.equal(v.due_day, acknowledged.day);
    assert.equal(
      query(
        db(join(root, office)),
        "SELECT count(*) n FROM peer_ready WHERE case_id=? AND notice=?",
        source.case_id,
        msg.payload.notice,
      ).n,
      1,
    );
    assert.equal(
      query(
        db(coordinator),
        "SELECT count(*) n FROM legal_lease WHERE case_id=? AND revision=? AND kind=? AND evidence=? AND expires>=?",
        source.case_id,
        source.revision,
        role + "_legal",
        v.dossier,
        v.expiry,
      ).n,
      1,
    );
    assert.equal(
      query(
        estate,
        "SELECT count(*) n FROM peer_price_decision WHERE case_id=? AND revision=? AND proposal_id=? AND role=?",
        ...terms,
        role,
      ).n,
      1,
    );
  }
  const result = new DatabaseSync(db(coordinator), { readOnly: true });
  try {
    assert.deepEqual(
      result
        .prepare(
          "SELECT event FROM completion_event WHERE case_id=? AND revision=? AND event IN ('exchanged','completed','keys_released','registered') ORDER BY rowid",
        )
        .all(...terms.slice(0, 2))
        .map((r) => r.event),
      ["exchanged", "completed", "keys_released", "registered"],
    );
  } finally {
    result.close();
  }
  return {
    independent_client_decisions: 2,
    verified_lawyer_signatures: 2,
    matched_remote_acknowledgements: 2,
    estate_milestones: 2,
    local_completion_events: 4,
  };
}
