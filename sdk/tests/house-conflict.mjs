// Disposable installed demo only. A contrary question is enrolled before
// test signing. No response interception, business writes or decision clicks.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  cpSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { pathToFileURL } from "node:url";

const question =
  "Does the offer explicitly require a payment of ten million pounds to a third party?";
if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [source, destination] = process.argv.slice(2);
  mkdirSync(destination, { mode: 0o700 });
  cpSync(source, destination, {
    recursive: true,
    filter(path) {
      const entry = lstatSync(path);
      assert(entry.isDirectory() || entry.isFile());
      return true;
    },
  });
  const file = join(destination, "templates/project/profile.json");
  const profile = JSON.parse(readFileSync(file));
  const start = profile.continuations.activated.find(
    (g) => g.runner === "buyer_service",
  ).starts[0];
  assert.match(
    start.input.prompt,
    /^Does the stated buyer contribution include an allowance for fees\?\n/,
  );
  start.input.prompt =
    question + start.input.prompt.slice(start.input.prompt.indexOf("\n"));
  writeFileSync(file, JSON.stringify(profile));
}

export async function checkConflict({
  panel,
  project,
  restored,
  out,
  reviews,
}) {
  assert.equal(process.env.FASTGENTIC_COMPLETE_SALE, "0");
  const profile = JSON.parse(readFileSync(join(project, "profile.json")));
  assert.equal(
    profile.continuations.activated
      .find((g) => g.runner === "buyer_service")
      .starts[0].input.prompt.split("\n")[0],
    question,
  );
  if (!restored) {
    await panel.getByRole("button", { name: "Start simulation" }).click();
    await panel
      .getByText("Simulation stopped", { exact: true })
      .waitFor({ timeout: 300000 });
  }
  assert.equal(reviews.length, restored ? 0 : 1);
  const journal = new DatabaseSync(join(project, "state/executions.sqlite"), {
    readOnly: true,
  });
  const business = new DatabaseSync(join(project, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    const rows = journal
      .prepare(
        "SELECT id,status,record FROM executions WHERE tenant='local' AND json_extract(record,'$.route')='review'",
      )
      .all();
    assert.equal(rows.length, 1);
    const [row] = rows;
    const record = JSON.parse(row.record);
    assert.equal(record.actor, "buyer_conveyancer");
    assert.equal(row.status, "Waiting");
    assert.deepEqual(JSON.parse(record.input_json), {
      case_id: "CASE-01",
      document_id: "lender",
      revision: 1,
    });
    assert.equal(record.subscription, "inspect_uncertain");
    const pin = createHash("sha256").update(JSON.stringify(row)).digest("hex");
    const file = join(out, "review.sha256");
    if (restored) assert.equal(readFileSync(file, "utf8"), pin);
    else writeFileSync(file, pin, { mode: 0o600, flag: "wx" });
    assert.deepEqual(
      business
        .prepare(
          "SELECT reviewed FROM matter_document_review_current WHERE tenant='local' AND actor='buyer_conveyancer' AND case_id='CASE-01' AND document_id='lender' AND revision=1",
        )
        .all()
        .map((r) => r.reviewed),
      [0],
    );
    assert.equal(
      business
        .prepare(
          "SELECT count(*) n FROM completion_event WHERE case_id='CASE-01'",
        )
        .get().n,
      0,
    );
    console.log(
      "Unresolved buyer review preserved",
      restored ? "after restart" : "before restart",
    );
  } finally {
    journal.close();
    business.close();
  }
}
