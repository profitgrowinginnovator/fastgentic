import { proposalRoute } from "../../federation/linked-proposal.mjs";
// Developer-operated transfer for two private, synthetic workspaces on this machine.
import { DatabaseSync } from "node:sqlite";
import { createPrivateKey } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { pairSigner } from "./pair-signer.mjs";
import { join } from "node:path";
import { invokeDelivery } from "./invoke-delivery.mjs";
import { read } from "../../travel/runtime.mjs";
import { signProposal, receive } from "../coordinator/proposal.mjs";
const caseId = "FG-CONV-001";
export function pair(buyer, coordinator) {
  pairSigner(
    join(buyer, "proposal-signer.pk8"),
    join(coordinator, "proposal-authority.json"),
    { source: "buyer-firm", case_id: caseId, enabled: true },
  );
}
export function currentBuyerProposal(buyer, execution) {
  if (!/^(?:local|resident)-[0-9]+-[0-9]+$/.test(execution))
    throw Error("Supply the buyer-firm proposal execution receipt");
  const store = new DatabaseSync(join(buyer, "state/executions.sqlite"), {
    readOnly: true,
  });
  const sql = new DatabaseSync(join(buyer, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    const record = JSON.parse(
      store.prepare("SELECT record FROM executions WHERE id=?").get(execution)
        ?.record ?? "null",
    );
    const profile = read(join(buyer, "deployment.json"));
    const identity = profile.identities.buyer_firm;
    const route = profile.routes.offer_propose_revision;
    const appDigest = JSON.parse(read(route.release).manifest).sha256;
    if (
      !identity ||
      record?.tenant !== identity.tenant ||
      record?.actor !== identity.actor ||
      record?.route !== "offer_propose_revision" ||
      record?.application_digest !== appDigest ||
      record?.contract !== "buyerfunding.offer_propose_revision@1" ||
      record?.status !== "completed"
    )
      throw Error(
        "Expected the completed proposal from the assigned buyer conveyancer",
      );
    const result = JSON.parse(record.output_json);
    const row = sql
      .prepare(
        "SELECT case_id,revision,price_pence,status FROM offer WHERE case_id=? AND revision=? AND status='proposed'",
      )
      .get(caseId, result.revision);
    if (
      !row ||
      row.case_id !== result.case_id ||
      row.price_pence !== result.price_pence ||
      row.status !== result.status
    )
      throw Error("The buyer firm has no matching current proposal");
    return row;
  } finally {
    sql.close();
    store.close();
  }
}

export async function transfer(buyer, coordinator, execution, apply) {
  const row = currentBuyerProposal(buyer, execution);
  const key = createPrivateKey({
    key: readFileSync(join(buyer, "proposal-signer.pk8")),
    format: "der",
    type: "pkcs8",
  });
  return receive(coordinator, signProposal(row, execution, key), apply);
}

export async function relayProposal(buyer, coordinator) {
  const ledger = join(buyer, "state/executions.sqlite");
  if (!existsSync(ledger)) return;
  const store = new DatabaseSync(ledger, { readOnly: true });
  const dest = new DatabaseSync(join(coordinator, "sql/business.sqlite"), {
    readOnly: true,
  });
  let id;
  try {
    const source = read(join(buyer, "deployment.json")).identities.buyer_firm;
    const baseline = dest
      .prepare(
        "SELECT revision FROM offer WHERE case_id=? AND status='accepted'",
      )
      .get(caseId);
    if (
      !baseline ||
      dest
        .prepare("SELECT 1 FROM offer WHERE case_id=? AND status='proposed'")
        .get(caseId)
    )
      return;
    id = store
      .prepare(
        "SELECT id FROM executions WHERE json_extract(record,'$.route')='offer_propose_revision' AND json_extract(record,'$.status')='completed' AND json_extract(record,'$.actor')=? AND json_extract(record,'$.tenant')=? AND json_extract(json_extract(record,'$.output_json'),'$.revision')=? ORDER BY rowid DESC LIMIT 1",
      )
      .get(source.actor, source.tenant, baseline.revision + 1)?.id;
  } finally {
    dest.close();
    store.close();
  }
  if (!id) return;
  const intakeRoute = proposalRoute(
    read(join(coordinator, "deployment.json")).routes,
  );
  const linked = intakeRoute !== "receive_proposal";
  return transfer(buyer, coordinator, id, (terms, verifiedSource) =>
    invokeDelivery(
      coordinator,
      "coordinator",
      "buyerfirm",
      intakeRoute,
      linked ? { ...terms, proposal_id: verifiedSource } : terms,
    ),
  );
}
