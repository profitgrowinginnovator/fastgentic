// Developer-operated transfer for two private, synthetic workspaces on this machine.
import { DatabaseSync } from "node:sqlite";
import { createPrivateKey } from "node:crypto";
import { readFileSync } from "node:fs";
import { pairSigner } from "./pair-signer.mjs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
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
export async function transfer(buyer, coordinator, execution) {
  if (!/^local-[0-9]+-[0-9]+$/.test(execution))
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
    const identity = read(join(buyer, "deployment.json")).identities.buyer_firm;
    if (
      !identity ||
      record?.tenant !== identity.tenant ||
      record?.actor !== identity.actor ||
      record?.route !== "offer_propose_revision" ||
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
    const key = createPrivateKey({
      key: readFileSync(join(buyer, "proposal-signer.pk8")),
      format: "der",
      type: "pkcs8",
    });
    return receive(coordinator, signProposal(row, execution, key));
  } finally {
    sql.close();
    store.close();
  }
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [action, buyer, coordinator, execution] = process.argv.slice(2);
  if (!buyer || !coordinator || !["pair", "send"].includes(action))
    throw Error(
      "Usage: node proposal-transfer.mjs pair|send BUYER_FIRM_DIR COORDINATOR_DIR [PROPOSAL_EXECUTION]",
    );
  if (action === "pair") {
    pair(buyer, coordinator);
    console.log("Buyer-firm verification key provisioned");
  } else console.log(await transfer(buyer, coordinator, execution));
}
