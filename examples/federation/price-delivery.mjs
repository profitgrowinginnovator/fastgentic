// A sender reads only its own firm's installed application and private records.
import { DatabaseSync } from "node:sqlite";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { clientRoles } from "./client-terms.mjs";
import { decisionPeers } from "./estate-consent.mjs";
import { connectPeer } from "./peer-client.mjs";
import { read, sha } from "../travel/runtime.mjs";

export function query(file, sql, ...args) {
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    return db.prepare(sql).get(...args);
  } finally {
    db.close();
  }
}

export function authorisedOutput(firm, id, route, name, actor) {
  const profile = read(join(firm, "deployment.json")),
    owner = profile.identities[actor];
  const row = query(
    join(firm, "state/executions.sqlite"),
    "SELECT record FROM executions WHERE id=?",
    id,
  );
  const record = row && JSON.parse(row.record);
  if (
    record?.status !== "completed" ||
    record.route !== route ||
    record.contract !== name + "." + route + "@1" ||
    record.tenant !== owner?.tenant ||
    record.actor !== owner.actor ||
    record.application_digest !==
      JSON.parse(read(profile.routes[route].release).manifest).sha256
  )
    throw Error("No matching authorised execution at the originating firm");
  return JSON.parse(record.output_json);
}

export async function sendPrice(firm, role, action, id, connection) {
  if (!Object.hasOwn(clientRoles, role)) throw Error("Choose buyer or seller");
  const db = join(firm, "sql/business.sqlite");
  let schema, terms, target, expectedAddress, receiptField;
  if (action === "circulate") {
    const row = authorisedOutput(
      firm,
      id,
      "circulate_survey_offer",
      "estatefirm",
      "estate_agent",
    );
    terms = query(
      db,
      `SELECT r.* FROM proposal_receipt r JOIN offer o USING(case_id,revision,price_pence)
      JOIN offer_circulation c USING(case_id,revision,price_pence) WHERE r.case_id=? AND r.revision=? AND r.price_pence=? AND o.status='proposed'`,
      row.case_id,
      row.revision,
      row.price_pence,
    );
    if (!terms) throw Error("No matching current circulated proposal");
    target = "willow-" + role + "-firm";
    expectedAddress = clientRoles[role].address;
    schema = "fastgentic.circulated-price@1";
    receiptField = "circulation_id";
  } else if (action === "decide") {
    const row = authorisedOutput(
      firm,
      id,
      "instruct_estate",
      clientRoles[role].application,
      role,
    );
    terms = query(
      db,
      `SELECT t.case_id,t.revision,t.price_pence,t.proposal_id,i.decision FROM client_terms t
      JOIN client_instruction i USING(case_id,revision) WHERE case_id=? AND revision=? AND price_pence=? AND proposal_id=? AND circulation_id=? AND decision=?
        AND revision=(SELECT max(revision) FROM client_terms WHERE case_id=t.case_id)`,
      row.case_id,
      row.revision,
      row.price_pence,
      row.proposal_id,
      row.circulation_id,
      row.decision,
    );
    if (!terms) throw Error("Missing or superseded client instruction");
    target = "willow-estate-firm";
    expectedAddress = decisionPeers.find((p) => p.role === role).address;
    schema = "fastgentic.price-decision@1";
    receiptField = "decision_id";
  } else throw Error("Choose circulate or decide");
  const config = read(connection);
  if (
    config.recipient !== target ||
    config.origin !== "http://" + expectedAddress
  )
    throw Error("Wrong price disclosure recipient");
  const { case_id, ...payload } = terms;
  const send = await connectPeer(connection);
  // A second human submission of the identical instruction can have a new execution ID.
  // Derive the wire ID from the authorised terms so retries converge at the recipient.
  const messageId = sha(
    JSON.stringify([
      schema,
      role,
      target,
      case_id,
      terms.revision,
      terms.price_pence,
      terms.proposal_id,
      terms.decision ?? null,
    ]),
  );
  const receipt = await send(
    messageId,
    schema,
    case_id,
    payload,
    Date.now() + 300000,
  );
  if (
    Object.keys(receipt).length !== Object.keys(terms).length + 1 ||
    receipt[receiptField] !== messageId ||
    !Object.entries(terms).every(([k, v]) => v === receipt[k])
  )
    throw Error("Price delivery receipt differs from the authorised terms");
  return receipt;
}
standaloneCommand: if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [firm, role, action, id, connection] = process.argv.slice(2);
  if (!connection)
    throw Error(
      "Supply ORIGIN_FIRM buyer|seller circulate|decide SOURCE_EXECUTION DESTINATION_CONNECTION",
    );
  console.log(
    JSON.stringify(await sendPrice(firm, role, action, id, connection)),
  );
}
