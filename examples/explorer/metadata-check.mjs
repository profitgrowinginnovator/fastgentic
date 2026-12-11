// Compare scope-filtered metadata to actual model receipts without printing generated text.
import assert from "node:assert/strict";
import { resolve, join } from "node:path";
import { mkdirSync, readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { prepareObserver } from "./prepare.mjs";
import { serveExplorer } from "./adapter.mjs";
import { buildExplorer } from "./build.mjs";
import { assets } from "../travel/runtime.mjs";
const workspace = resolve(process.argv[2]),
  out = resolve(process.argv[3]);
mkdirSync(out, { mode: 0o700 });
const db = new DatabaseSync(join(workspace, "state/executions.sqlite"), {
  readOnly: true,
});
let row, expected;
try {
  for (const candidate of db
    .prepare(
      "SELECT execution,receipt FROM effects WHERE target='model-compose' AND receipt IS NOT NULL",
    )
    .all()) {
    const bytes = JSON.parse(candidate.receipt).completed;
    if (!bytes) continue;
    const value = JSON.parse(Buffer.from(bytes));
    if (value.tokens && value.model) {
      row = candidate;
      expected = value;
      break;
    }
  }
} finally {
  db.close();
}
assert.ok(row, "actual model receipt required");
const observer = await prepareObserver(
  workspace,
  join(out, "observer"),
  join(assets, "pr-20/observer/infrastructure.wasm"),
);
await buildExplorer(join(out, "web"));
const service = await serveExplorer({
  sources: [{ id: "model", label: "Actual model receipts", ...observer }],
  web: join(out, "web"),
  tokenFile: join(out, "operator.token"),
});
try {
  const response = await fetch(service.url + "/effects", {
    method: "POST",
    headers: {
      authorization:
        "Bearer " + readFileSync(join(out, "operator.token"), "utf8"),
      "content-type": "application/json",
    },
    body: JSON.stringify({
      source: "model",
      execution: row.execution,
      after: null,
    }),
    signal: AbortSignal.timeout(120000),
  });
  assert.equal(response.status, 200);
  const page = await response.json();
  const fields = page.effects.find((e) => e.target === "model-compose").fields;
  assert.equal(fields["/model"], expected.model);
  assert.equal(fields["/tokens/input"], expected.tokens.input);
  assert.equal(fields["/tokens/output"], expected.tokens.output);
  assert.ok(!JSON.stringify(page).includes(expected.text));
  assert.ok(
    page.effects.every((e) => !("receipt" in e) && !("input_digest" in e)),
  );
  console.log(
    JSON.stringify({
      result: "passed",
      execution: row.execution,
      model: fields["/model"],
      input_tokens: fields["/tokens/input"],
      output_tokens: fields["/tokens/output"],
      generated_text_excluded: true,
      raw_receipts_excluded: true,
      cost: "Unavailable",
    }),
  );
} finally {
  await service.close();
}
