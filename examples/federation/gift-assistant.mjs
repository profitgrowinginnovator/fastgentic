// The fixture is the only permitted evidence. Private buyer approval is separate from the MCP credential.
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";
import { assistantListener } from "./assistant-listener.mjs";

const address = "127.0.0.1:49551";
const fields = {
  case_id: "text",
  revision: "integer",
  digest: "text",
  state: "text",
  data_hex: "text",
};
const output = ["case_id", "revision", "digest", "state"];
const request = ["case_id", "revision", "digest"];
const toolInputs = {
  gift_request: [],
  propose_gift: ["digest"],
  submit_gift: ["digest", "data_hex"],
};
const descriptions = {
  gift_request:
    "Check the assigned buyer's gifted-deposit request and disclosure status.",
  propose_gift:
    "Ask the buyer to share the referenced synthetic declaration with their conveyancer.",
  submit_gift:
    "Submit the specific synthetic declaration authorised by the buyer.",
};
export function giftCatalogue() {
  const text = (min, max) => ({
    type: "string",
    minLength: min,
    maxLength: max,
  });
  const tools = Object.entries(toolInputs).map(([name, args]) => ({
    name,
    contract: "buyerfunding." + name + "@1",
    description: descriptions[name],
    bound_input: { case_id: "FG-CONV-001", revision: 1 },
    schema: {
      type: "object",
      properties: Object.fromEntries(
        args.map((k) => [k, k === "digest" ? text(64, 64) : text(2, 4096)]),
      ),
      additionalProperties: false,
      ...(args.length ? { required: args } : {}),
    },
    output: {
      type: "object",
      properties: Object.fromEntries(
        output.map((k) => [
          k,
          { type: k === "revision" ? "integer" : "string" },
        ]),
      ),
      additionalProperties: false,
      required: output,
    },
  }));
  tools.push({
    name: "request_gift_review",
    contract: "buyerfunding.request_gift_review@1",
    description:
      "Request buyer review of the synthetic declaration. The buyer authorises disclosure separately.",
    form: {
      catalogue: "fastgentic.form@1",
      title: "Gift declaration sharing request",
      field: {
        type: "checkbox",
        name: "request_review",
        label: "Ask the buyer to review this declaration",
      },
      action: { type: "submit", label: "Send review request" },
    },
    schema: {
      type: "object",
      properties: { request_review: { type: "boolean" } },
      required: ["request_review"],
      additionalProperties: false,
    },
    output: tools[0].output,
  });
  return { tools };
}
export function installGiftAssistant(stage, records) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE gift_disclosure(case_id TEXT NOT NULL,revision INTEGER NOT NULL,digest TEXT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('proposed','approved','revoked','submitted')),expires INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(case_id,revision),FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)) STRICT;
CREATE TRIGGER record_disclosed_gift AFTER UPDATE OF state ON gift_disclosure WHEN NEW.state='submitted' AND OLD.state='approved' BEGIN
 INSERT INTO gift_submission(case_id,revision,data_hex,digest)
 SELECT NEW.case_id,NEW.revision,data_hex,digest FROM gift_fixture WHERE digest=NEW.digest;
END;
`,
  );
  const add = recordInstaller(
    stage,
    records,
    "gift_disclosure",
    "case_id",
    fields,
  );
  const current = `EXISTS(SELECT 1 FROM offer o JOIN funding_evidence f USING(case_id,revision) WHERE o.case_id=?1 AND o.revision=?2
    AND o.status='accepted' AND f.source='gift' AND f.evidence IS NULL AND NOT EXISTS(SELECT 1 FROM funding_agreement a WHERE a.case_id=o.case_id AND a.revision>o.revision))`;
  const pending =
    "NOT EXISTS(SELECT 1 FROM gift_submission g WHERE g.case_id=?1 AND g.revision=?2)";
  const key = "case_id=?1 AND revision=?2 AND digest=?3";
  const read = (states) =>
    `SELECT case_id,revision,digest,state FROM gift_disclosure WHERE ${key} AND state IN (${states})`;
  const declined = " UNION ALL SELECT ?1,?2,?3,'denied' LIMIT 1";
  add("gift_request", ["case_id", "revision"], output, [
    [
      "read",
      `SELECT ?1 AS case_id,?2 AS revision,f.digest,
   CASE WHEN EXISTS(SELECT 1 FROM gift_submission WHERE case_id=?1 AND revision=?2) THEN 'submitted'
        WHEN d.state='approved' AND d.expires<=unixepoch() THEN 'expired' ELSE coalesce(d.state,'requested') END state
   FROM gift_fixture f LEFT JOIN gift_disclosure d ON d.case_id=?1 AND d.revision=?2 AND d.digest=f.digest WHERE ${current}`,
    ],
  ]);
  add("propose_gift", request, output, [
    [
      "write",
      `INSERT INTO gift_disclosure(case_id,revision,digest,state)
    SELECT ?1,?2,f.digest,'proposed' FROM gift_fixture f WHERE f.digest=?3 AND ${current} AND ${pending} ON CONFLICT DO NOTHING`,
    ],
    ["read", read("'proposed'") + " AND " + current + declined],
  ]);
  const form = recordInstaller(stage, records, "gift_disclosure", "case_id", {
    ...fields,
    request_review: "boolean",
  });
  // The single-case form binds its resource and purpose on the signed application route.
  form("request_gift_review", ["request_review"], output, [
    [
      "write",
      `INSERT INTO gift_disclosure(case_id,revision,digest,state)
      SELECT o.case_id,o.revision,g.digest,'proposed' FROM offer o CROSS JOIN gift_fixture g JOIN funding_evidence f USING(case_id,revision)
      WHERE ?1=1 AND o.case_id='FG-CONV-001' AND o.revision=1 AND o.status='accepted' AND f.source='gift' AND f.evidence IS NULL
      AND NOT EXISTS(SELECT 1 FROM funding_agreement a WHERE a.case_id=o.case_id AND a.revision>o.revision)
      AND NOT EXISTS(SELECT 1 FROM gift_submission x WHERE x.case_id=o.case_id AND x.revision=o.revision) ON CONFLICT DO NOTHING`,
    ],
    [
      "read",
      `SELECT o.case_id,o.revision,g.digest,coalesce(d.state,'requested') state FROM offer o CROSS JOIN gift_fixture g LEFT JOIN gift_disclosure d USING(case_id,revision,digest)
      WHERE ?1 IN (0,1) AND o.case_id='FG-CONV-001' AND o.revision=1 AND o.status='accepted'
      AND NOT EXISTS(SELECT 1 FROM funding_agreement a WHERE a.case_id=o.case_id AND a.revision>o.revision)`,
    ],
  ]);
  add("approve_gift_share", request, output, [
    [
      "write",
      `UPDATE gift_disclosure SET state='approved',expires=unixepoch()+300 WHERE ${key} AND state IN ('proposed','revoked','approved') AND ${current} AND ${pending}`,
    ],
    ["read", read("'approved'") + " AND expires>unixepoch() AND " + current],
  ]);
  add("revoke_gift_share", request, output, [
    [
      "write",
      `UPDATE gift_disclosure SET state='revoked',expires=0 WHERE ${key} AND state IN ('approved','proposed')`,
    ],
    ["read", read("'revoked'")],
  ]);
  add("submit_gift", [...request, "data_hex"], output, [
    [
      "write",
      `UPDATE gift_disclosure SET state='submitted' WHERE ${key} AND state='approved'
     AND expires>unixepoch() AND ${current} AND ${pending} AND EXISTS(SELECT 1 FROM gift_fixture WHERE digest=?3 AND data_hex=?4)`,
    ],
    [
      "read",
      read("'submitted'") +
        " AND EXISTS(SELECT 1 FROM gift_submission g WHERE g.case_id=?1 AND g.revision=?2 AND g.digest=?3 AND g.data_hex=?4)" +
        declined,
    ],
  ]);
}

export function configureGiftAssistant(work, terms, caps, tenant) {
  return assistantListener(work, terms, caps, {
    tenant,
    route: "gift_assistant",
    actor: "assigned-buyer-assistant",
    address,
    tools: [...Object.keys(toolInputs), "request_gift_review"],
  });
}
