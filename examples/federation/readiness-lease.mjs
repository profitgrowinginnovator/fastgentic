import plans from "../../sdk/tests/house-record-plan.cjs";
// Derived only for the federated profile. Both the signed exchange command and its UI use this view.
import { readFileSync, writeFileSync, appendFileSync } from "node:fs";
import { join } from "node:path";
export function installLegalLeases(stage, definitions) {
  const schema = join(stage, "schema.sql");
  // The demo SQLite VFS clock has one-second precision. Expire locally before the recipient may amend.
  const clock = "(unixepoch()+1)*1000";
  appendFileSync(
    schema,
    `
CREATE TABLE legal_lease(case_id TEXT NOT NULL,revision INTEGER NOT NULL,kind TEXT NOT NULL,evidence TEXT NOT NULL,expires INTEGER NOT NULL,PRIMARY KEY(case_id,revision,kind)) STRICT;
CREATE TRIGGER record_verified_lease AFTER INSERT ON legal_lease BEGIN
 INSERT INTO shared_fact(case_id,revision,kind,evidence) VALUES(NEW.case_id,NEW.revision,NEW.kind,NEW.evidence) ON CONFLICT DO NOTHING;
END;
`,
  );
  const old = "CREATE VIEW exchange_ready AS";
  const text = readFileSync(schema, "utf8");
  if (
    text.split(old).length !== 2 ||
    text.split("CREATE TRIGGER public_authorities").length !== 2
  )
    throw Error("Expected one coordinator eligibility view");
  writeFileSync(
    schema,
    text.replace(old, "CREATE VIEW local_exchange_ready AS").replace(
      "CREATE TRIGGER public_authorities",
      `CREATE VIEW exchange_ready AS SELECT r.case_id,r.revision FROM local_exchange_ready r
WHERE (SELECT count(*) FROM legal_lease l JOIN shared_fact f USING(case_id,revision,kind,evidence)
WHERE l.case_id=r.case_id AND l.revision=r.revision AND l.kind IN ('buyer_legal','seller_legal') AND l.expires>${clock})=2;
CREATE TRIGGER public_authorities`,
    ),
  );
  for (const role of ["buyer", "seller"]) {
    const route = role + "_legal",
      cap = definitions.capabilities[route];
    cap.config.entities.shared_fact.fields.expires = "integer";
    cap.config.inputs.expires = "integer";
    for (const stmt of cap.config.statements)
      stmt.parameters.push(["expires", "expires"]);
    plans.specialize(stage, definitions, route, 0, route + "_set", (source) => {
      const original = source.trim();
      if (
        !original.startsWith(
          "INSERT INTO shared_fact(case_id,revision,kind,evidence)",
        ) ||
        !original.includes("',?3 FROM") ||
        !original.endsWith("ON CONFLICT DO NOTHING")
      )
        throw Error("Unexpected authority statement");
      return original
        .replace(
          "INSERT INTO shared_fact(case_id,revision,kind,evidence)",
          "INSERT INTO legal_lease(case_id,revision,kind,evidence,expires)",
        )
        .replace("',?3 FROM", "',?3,?4 FROM")
        .replace(
          "ON CONFLICT DO NOTHING",
          `AND ?4>${clock} AND ?4<=${clock}+300000 ON CONFLICT(case_id,revision,kind) DO UPDATE SET expires=max(legal_lease.expires,excluded.expires) WHERE legal_lease.evidence=excluded.evidence`,
        );
    });
    plans.specialize(
      stage,
      definitions,
      route,
      1,
      route + "_get",
      (source) =>
        source +
        ` AND EXISTS(SELECT 1 FROM legal_lease l WHERE l.case_id=?1 AND l.revision=?2 AND l.kind='${route}' AND l.evidence=?3 AND l.expires>=?4 AND ?4>${clock})`,
    );
  }
}
