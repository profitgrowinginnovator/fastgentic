import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";
import { assistantListener } from "./assistant-listener.mjs";
const fields = {
  case_id: "text",
  revision: "integer",
  proposal_id: "text",
  sequence: "integer",
  day: "integer",
};
const keys = Object.keys(fields);
const shape = (names) =>
  Object.fromEntries(
    names.map((k) => [
      k,
      { type: fields[k] === "integer" ? "integer" : "string" },
    ]),
  );
export const sellerDateTools = [
  "current_date_instruction",
  "suggest_client_day",
].map((name) => ({
  name,
  contract: "sellerfirm." + name + "@1",
  description:
    name === "suggest_client_day"
      ? "Ask the seller to review a proposed completion day."
      : "Read the seller’s current date instruction.",
  bound_input: { case_id: "FG-CONV-001" },
  schema:
    name === "suggest_client_day"
      ? {
          type: "object",
          additionalProperties: false,
          required: ["revision", "sequence", "day"],
          properties: {
            revision: { type: "integer", minimum: 2, maximum: 2147483647 },
            sequence: { type: "integer", minimum: 1, maximum: 32 },
            day: { type: "integer", minimum: 1, maximum: 365 },
          },
        }
      : { type: "object", additionalProperties: false, properties: {} },
  output: {
    type: "object",
    properties: shape(keys),
    required: keys,
    additionalProperties: false,
  },
}));
export function configureSellerAssistant(work, inbox, caps, tenant) {
  return assistantListener(work, inbox, caps, {
    tenant,
    route: "date_assistant",
    address: "127.0.0.1:49552",
    actor: "assigned-seller-assistant",
    tools: sellerDateTools.map((t) => t.name),
  });
}
export function installSellerSuggestions(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE assistant_day(case_id TEXT NOT NULL, revision INTEGER NOT NULL,sequence INTEGER NOT NULL, day INTEGER NOT NULL CHECK(day BETWEEN 1 AND 365), expires INTEGER NOT NULL,
PRIMARY KEY(case_id,revision,sequence), FOREIGN KEY(case_id,revision) REFERENCES client_instruction(case_id,revision)) STRICT;
`,
  );
  const install = recordInstaller(
    stage,
    records,
    "assistant_day",
    "case_id",
    fields,
  );
  const valid = `t.case_id=?1 AND t.revision=(SELECT max(revision) FROM client_terms WHERE case_id=?1) AND i.decision='accept'`;
  const next =
    "coalesce((SELECT max(sequence) FROM client_date c WHERE c.case_id=t.case_id AND c.revision=t.revision),0)+1";
  const current = `SELECT t.case_id,t.revision,t.proposal_id,s.sequence,s.day FROM client_terms t JOIN client_instruction i USING(case_id,revision) JOIN assistant_day s USING(case_id,revision) WHERE ${valid} AND s.sequence=${next} AND s.expires>unixepoch()`;
  install(
    "suggest_client_day",
    ["case_id", "revision", "sequence", "day"],
    keys,
    [
      [
        "write",
        `INSERT INTO assistant_day SELECT t.case_id,t.revision,?3,?4,unixepoch()+300 FROM client_terms t JOIN client_instruction i USING(case_id,revision)
    WHERE ${valid} AND t.revision=?2 AND ?3=${next} AND ?3<=32 AND ?4 BETWEEN 1 AND 365
    ON CONFLICT(case_id,revision,sequence) DO UPDATE SET day=excluded.day,expires=excluded.expires WHERE assistant_day.expires<=unixepoch()`,
      ],
      ["read", current + " AND t.revision=?2 AND s.sequence=?3 AND s.day=?4"],
    ],
  );
  install("review_assistant_day", ["case_id"], keys, [["read", current]]);
}
