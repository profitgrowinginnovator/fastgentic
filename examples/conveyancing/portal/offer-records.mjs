import { appendFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// Requests bind browser instructions to the coordinator's proposed row and human wait.
export function addOfferInbox(stage, definitions) {
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE offer_request (
 execution TEXT NOT NULL, revision INTEGER NOT NULL, role TEXT NOT NULL CHECK(role IN ('buyer','seller')),
 case_id TEXT NOT NULL, offer_revision INTEGER NOT NULL, price_pence INTEGER NOT NULL,
 expires INTEGER NOT NULL, closed INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(execution,revision), UNIQUE(case_id,offer_revision,role,execution)
) STRICT;
CREATE TABLE offer_response (
 execution TEXT NOT NULL, revision INTEGER NOT NULL, event_id TEXT PRIMARY KEY,
 envelope TEXT NOT NULL, outcome TEXT CHECK(outcome IN ('rejected','delivered'))
) STRICT;
`,
  );
  const types = {
    execution: "text",
    revision: "integer",
    role: "text",
    case_id: "text",
    offer_revision: "integer",
    price_pence: "integer",
    expires: "integer",
    event_id: "text",
    envelope: "text",
    outcome: "text",
  };
  const fields = (names) => Object.fromEntries(names.map((n) => [n, types[n]]));
  const prompt = [
    "execution",
    "revision",
    "role",
    "case_id",
    "offer_revision",
    "price_pence",
    "expires",
  ];
  function capability(name, inputs, outputs, sql) {
    const statements = [];
    for (const [mode, query] of sql) {
      const id = name + "_" + mode;
      writeFileSync(join(stage, "statements", id + ".sql"), query);
      statements.push({
        id,
        entity: "offer_request",
        mode,
        parameters: inputs.map((k) => [k, k]),
        columns: mode === "write" ? [] : outputs,
      });
    }
    definitions.capabilities[name] = {
      kind: "fastgentic.sor@1",
      permissions: [
        "fs:sql",
        "invoke:sql",
        ...statements.map((s) => "sql:" + s.id),
      ].sort(),
      config: {
        schema_version: 1,
        entities: {
          offer_request: { key: "execution", fields: types, relations: [] },
        },
        inputs: fields(inputs),
        outputs: Object.fromEntries(outputs.map((k) => [k, k])),
        output_types: fields(outputs),
        statements,
      },
    };
  }
  capability("publish_offer_request", prompt, prompt, [
    [
      "write",
      `INSERT INTO offer_request(execution,revision,role,case_id,offer_revision,price_pence,expires)
      SELECT ?1,?2,?3,o.case_id,o.revision,o.price_pence,?7 FROM offer o WHERE o.case_id=?4 AND o.revision=?5 AND o.price_pence=?6 AND o.status='proposed' AND ?3 IN ('buyer','seller') ON CONFLICT DO NOTHING`,
    ],
    [
      "read",
      `SELECT ${prompt} FROM offer_request WHERE execution=?1 AND revision=?2 AND role=?3 AND case_id=?4 AND offer_revision=?5 AND price_pence=?6 AND expires=?7 AND closed=0`,
    ],
  ]);
  for (const role of ["buyer", "seller"]) {
    const scope = `q.role='${role}' AND q.case_id='FG-CONV-001' AND q.closed=0 AND q.expires>unixepoch()*1000 AND EXISTS(SELECT 1 FROM offer o WHERE o.case_id=q.case_id AND o.revision=q.offer_revision AND o.status='proposed')`;
    capability(role + "_offer_request", ["case_id"], prompt, [
      [
        "read",
        `SELECT ${prompt} FROM offer_request q WHERE q.case_id=?1 AND ${scope} ORDER BY q.rowid DESC LIMIT 1`,
      ],
    ]);
    capability(
      role + "_offer_receipt",
      ["event_id"],
      ["event_id", "outcome"],
      [
        [
          "read",
          `SELECT r.event_id,COALESCE(r.outcome,'queued') AS outcome FROM offer_response r JOIN offer_request q USING(execution,revision) WHERE r.event_id=?1 AND q.role='${role}' AND q.case_id='FG-CONV-001'`,
        ],
      ],
    );
    const keys = ["execution", "revision", "event_id", "envelope"];
    capability(
      role + "_offer_response",
      keys,
      ["event_id"],
      [
        [
          "write",
          `INSERT INTO offer_response(execution,revision,event_id,envelope) SELECT ?1,?2,?3,?4 FROM offer_request q WHERE q.execution=?1 AND q.revision=?2 AND ${scope} AND length(?3)=36 AND length(?4) BETWEEN 1 AND 2048 AND (SELECT count(*) FROM offer_response r WHERE r.execution=?1 AND r.revision=?2)<16 AND (SELECT count(*) FROM offer_response r WHERE r.execution=?1 AND r.revision=?2 AND r.outcome IS NULL)<4 ON CONFLICT DO NOTHING`,
        ],
        [
          "read",
          `SELECT r.event_id FROM offer_response r JOIN offer_request q USING(execution,revision) WHERE r.execution=?1 AND r.revision=?2 AND r.event_id=?3 AND r.envelope=?4 AND ${scope}`,
        ],
      ],
    );
  }
}
