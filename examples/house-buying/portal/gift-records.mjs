// Private buyer-firm projection. The only permitted upload is the supplied synthetic declaration.
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
export function installGiftRecords(stage, definition) {
  const docs = new URL("../knowledge/documents/", import.meta.url);
  const bytes = readFileSync(new URL("gift.md", docs));
  const digest = createHash("sha256").update(bytes).digest("hex");
  const manifest = JSON.parse(
    readFileSync(new URL("index.json", docs), "utf8"),
  );
  if (
    !bytes.length ||
    bytes.length > 2048 ||
    manifest.find((d) => d.id === "gift")?.sha256 !== digest
  )
    throw Error("Gift declaration differs from the manifest");
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE gift_fixture(data_hex TEXT PRIMARY KEY,digest TEXT NOT NULL) STRICT;
INSERT INTO gift_fixture VALUES('${bytes.toString("hex")}','${digest}');
CREATE TABLE gift_submission(case_id TEXT NOT NULL,revision INTEGER NOT NULL,data_hex TEXT NOT NULL REFERENCES gift_fixture(data_hex),digest TEXT NOT NULL,task TEXT NOT NULL DEFAULT '',deadline INTEGER NOT NULL DEFAULT ((unixepoch()+86400)*1000),PRIMARY KEY(case_id,revision),FOREIGN KEY(case_id,revision) REFERENCES offer(case_id,revision)) STRICT;
`,
  );
  const sql = {
    gift_submit:
      "INSERT INTO gift_submission(case_id,revision,data_hex,digest) SELECT o.case_id,o.revision,?3,f.digest FROM offer o JOIN gift_fixture f ON f.data_hex=?3 WHERE o.case_id=?1 AND o.revision=?2 AND o.status='accepted' ON CONFLICT(case_id,revision) DO NOTHING",
    gift_receipt:
      "SELECT case_id,revision,digest,task,deadline FROM gift_submission WHERE case_id=?1 AND revision=?2 AND data_hex=?3",
    gift_link:
      "UPDATE gift_submission SET task=?3 WHERE case_id=?1 AND revision=?2 AND task='' AND length(?3) BETWEEN 1 AND 160",
    gift_linked:
      "SELECT task FROM gift_submission WHERE case_id=?1 AND revision=?2 AND task=?3",
    gift_read:
      "SELECT case_id,revision,digest,data_hex,task FROM gift_submission WHERE case_id=?1 AND revision=?2",
  };
  for (const [name, statement] of Object.entries(sql))
    writeFileSync(join(stage, "statements", name + ".sql"), statement);
  const fields = {
    case_id: "text",
    revision: "integer",
    data_hex: "text",
    digest: "text",
    task: "text",
    deadline: "integer",
  };
  function route(input, output, statements) {
    const select = (names) =>
      Object.fromEntries(names.map((k) => [k, fields[k]]));
    return {
      kind: "fastgentic.sor@1",
      permissions: [
        "fs:sql",
        "invoke:sql",
        ...statements.map((s) => "sql:" + s),
      ].sort(),
      config: {
        schema_version: 1,
        entities: {
          gift_submission: { key: "case_id", fields, relations: [] },
        },
        inputs: select(input),
        output_types: select(output),
        outputs: Object.fromEntries(output.map((k) => [k, k])),
        statements: statements.map((id) => ({
          entity: "gift_submission",
          id,
          mode: ["gift_submit", "gift_link"].includes(id) ? "write" : "read",
          parameters: input.map((k) => [k, k]),
          columns: ["gift_submit", "gift_link"].includes(id) ? [] : output,
        })),
      },
    };
  }
  const keys = ["case_id", "revision"];
  const routes = {
    upload_gift: route(
      [...keys, "data_hex"],
      [...keys, "digest", "task", "deadline"],
      ["gift_submit", "gift_receipt"],
    ),
    link_gift_task: route(
      [...keys, "task"],
      ["task"],
      ["gift_link", "gift_linked"],
    ),
    read_gift: route(
      keys,
      [...keys, "digest", "data_hex", "task"],
      ["gift_read"],
    ),
  };
  Object.assign(definition.capabilities, routes);
  for (const key of Object.keys(routes))
    definition.exports[key] = { protocols: [] };
  return bytes.toString("hex");
}
