import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { prepare, host, open, advance } from "./session.mjs";
process.umask(0o077);
const temp = mkdtempSync(join(tmpdir(), "fg-withdraw-")),
  dir = join(temp, "coordinator");
try {
  await prepare(dir);
  const case_id = "FG-CONV-001";
  const submit = (actor, route, input) =>
    host(dir, "run", actor, route, "coordinator." + route + "@1", input);
  const proposal = await submit("buyerfirm", "receive_proposal", {
    case_id,
    revision: 2,
    price_pence: 61500000,
  });
  assert.equal(proposal.status, "completed");
  const waiting = await advance(dir, await open(dir));
  assert.equal(waiting.subscription, "buyer_acceptance");
  const input = { case_id, revision: 1, evidence: "a".repeat(64) };
  assert.equal(
    (await submit("coordinator", "withdraw", input)).status,
    "completed",
  );
  assert.equal(
    (await submit("coordinator", "withdraw", input)).status,
    "completed",
  );
  assert.equal(
    (await submit("coordinator", "exchange", input)).status,
    "failed",
  );
  assert.equal(
    (await submit("estate_agent", "release_keys", input)).status,
    "failed",
  );
  const retry = await advance(dir, await open(dir));
  console.log("Consent attempt after withdrawal", retry);
  assert.ok(
    retry.status === "failed" ||
      (retry.status === "waiting" && retry.subscription === "effects"),
    JSON.stringify(retry),
  );
  const cancelled = await host(
    dir,
    "cancel",
    "engine",
    waiting.execution,
    String(waiting.revision),
  );
  assert.equal(cancelled.status, "cancelled");
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db.prepare("SELECT count(*) AS n FROM completion_event").get().n,
      1,
    );
  } finally {
    db.close();
  }
  console.log("Pending consent cancelled after withdrawal", waiting.execution);
} finally {
  rmSync(temp, { recursive: true, force: true });
}
