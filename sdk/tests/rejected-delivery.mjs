import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { join } from "node:path";

// Redacted delivery errors are insufficient evidence by themselves.
export async function verifyRejectedDelivery(dir, tenant, wait, attempt) {
  const pending = () => {
    const journal = new DatabaseSync(join(dir, "state/executions.sqlite"), {
      readOnly: true,
    });
    try {
      const row = journal
        .prepare(
          "SELECT record FROM executions WHERE tenant=? AND id=? AND status='Waiting'",
        )
        .get(tenant, wait.execution);
      assert.ok(row);
      const record = JSON.parse(row.record);
      assert.equal(record.subscription, wait.subscription);
      assert.equal(record.revision, wait.revision);
      return row.record;
    } finally {
      journal.close();
    }
  };
  const before = pending();
  await assert.rejects(
    attempt,
    (error) =>
      error.code === 1 &&
      /^(?:Denied|event delivery unavailable)$/i.test(error.stderr.trim()),
  );
  assert.equal(pending(), before);
}
