import { preparedAddress } from "../demo-endpoint.mjs";
import { installClientDates } from "./date-consent.mjs";
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";
import { firmInbox, provisionConnection } from "./seller-inbox.mjs";

export const clientRoles = {
  buyer: {
    application: "buyerfunding",
    address: preparedAddress("127.0.0.1:49547"),
    folder: "buyer-infrastructure",
  },
  seller: {
    application: "sellerfirm",
    address: preparedAddress("127.0.0.1:49548"),
    folder: "seller-infrastructure",
  },
};
const termFields = [
  "case_id",
  "revision",
  "price_pence",
  "proposal_id",
  "circulation_id",
];
export function circulationBinding(role) {
  const { application } = clientRoles[role];
  return {
    target: "receive_circulation",
    contract: application + ".receive_circulation@1",
    message_id_field: "circulation_id",
    structured: {
      schema: "fastgentic.circulated-price@1",
      peer: "estate-firm",
      resource_field: "case_id",
      resource: "FG-CONV-001",
    },
    discovery: {
      name: "Circulated price for the " + role,
      version: "1",
      description: "Receive current terms from the appointed estate firm.",
    },
  };
}
export function clientInbox(work, tenant, permissions, role) {
  const { address, folder } = clientRoles[role];
  const inbox = firmInbox({
    tenant,
    permissions,
    address,
    folder,
    peer: "estate-firm",
    target: "receive_circulation",
    route: "estate_circulation",
  });
  provisionConnection(join(work, "estate-circulation.json"), inbox.connection);
  return inbox;
}
export function installClientTerms(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE client_terms(case_id TEXT NOT NULL CHECK(case_id='FG-CONV-001'), revision INTEGER NOT NULL CHECK(revision>1),
  price_pence INTEGER NOT NULL CHECK(price_pence BETWEEN 1 AND 100000000000), proposal_id TEXT NOT NULL UNIQUE CHECK(length(proposal_id) BETWEEN 1 AND 128),
  circulation_id TEXT NOT NULL UNIQUE CHECK(length(circulation_id) BETWEEN 1 AND 128), PRIMARY KEY(case_id,revision)) STRICT;
CREATE TABLE client_instruction(case_id TEXT NOT NULL,revision INTEGER NOT NULL, decision TEXT NOT NULL CHECK(decision IN ('accept','decline')),
  PRIMARY KEY(case_id,revision), FOREIGN KEY(case_id,revision) REFERENCES client_terms(case_id,revision)) STRICT;
`,
  );
  installClientDates(stage, records);
  const fields = {
    case_id: "text",
    revision: "integer",
    price_pence: "integer",
    proposal_id: "text",
    circulation_id: "text",
    decision: "text",
  };
  const terms = recordInstaller(
    stage,
    records,
    "client_terms",
    "circulation_id",
    fields,
  );
  const key =
    "case_id=?1 AND revision=?2 AND price_pence=?3 AND proposal_id=?4 AND circulation_id=?5";
  const current =
    "revision=(SELECT max(revision) FROM client_terms WHERE case_id=?1)";
  terms(
    "receive_circulation",
    termFields,
    termFields,
    [
      [
        "write",
        "INSERT INTO client_terms SELECT ?1,?2,?3,?4,?5 WHERE ?2=coalesce((SELECT max(revision) FROM client_terms WHERE case_id=?1),1)+1 ON CONFLICT DO NOTHING",
      ],
      [
        "read",
        `SELECT ${termFields} FROM client_terms WHERE ${key} AND ${current}`,
      ],
    ],
    "circulate",
  );
  terms(
    "read_circulation",
    ["case_id"],
    termFields,
    [
      [
        "read",
        `SELECT ${termFields} FROM client_terms WHERE case_id=?1 AND ${current}`,
      ],
    ],
    "terms",
  );
  const signed = [...termFields, "decision"];
  const instruction = recordInstaller(
    stage,
    records,
    "client_instruction",
    "case_id",
    fields,
  );
  instruction(
    "instruct_estate",
    signed,
    signed,
    [
      [
        "write",
        `INSERT INTO client_instruction SELECT case_id,revision,?6 FROM client_terms WHERE ${key} AND ${current} AND ?6 IN ('accept','decline') ON CONFLICT DO NOTHING`,
      ],
      [
        "read",
        `SELECT ${signed} FROM client_terms JOIN client_instruction USING(case_id,revision) WHERE ${key} AND ${current} AND decision=?6`,
      ],
    ],
    "instruct",
  );
}
