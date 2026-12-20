// Independent, disposable copy of the signed test's database. Never touch the writer.
import { DatabaseSync } from "node:sqlite";
import { copyFileSync, mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
const dir = mkdtempSync(join(tmpdir(), "audit-retention-"));
try {
  const copy = join(dir, "copy.sqlite");
  copyFileSync("target/pr-04/operations/executions.sqlite", copy);
  const db = new DatabaseSync(copy);
  try {
    const count = () =>
      db.prepare("SELECT count(*) n FROM execution_audit").get().n;
    const n = count();
    assert(n > 0);
    assert.throws(() => db.exec("DELETE FROM execution_audit"), /append only/);
    assert.throws(
      () => db.exec("UPDATE execution_audit SET body='{}'"),
      /append only/,
    );
    db.exec("DELETE FROM outbox");
    assert.equal(count(), n);
    function verify() {
      const heads = new Map();
      for (const row of db
        .prepare("SELECT * FROM execution_audit ORDER BY handle,seq")
        .all()) {
        const hash = createHash("sha256");
        for (const part of [row.tenant, "audit", row.body]) {
          const length = Buffer.alloc(8);
          length.writeBigUInt64BE(BigInt(Buffer.byteLength(part)));
          hash.update(length).update(part);
        }
        assert.equal(row.checksum, hash.digest("hex"));
        const event = JSON.parse(row.body);
        assert.equal(event.previous, heads.get(row.handle) ?? null);
        assert.equal(event.seq, row.seq);
        assert.equal(event.execution, row.handle);
        heads.set(row.handle, row.checksum);
      }
      assert.equal(heads.size, 2);
    }
    verify();
    // A database owner can change schema. An independent check must catch changed bytes.
    db.exec(
      "DROP TRIGGER audit_no_update; UPDATE execution_audit SET body='{}' WHERE seq=1",
    );
    assert.throws(verify, assert.AssertionError);
    console.log({ retained: n, changedBytesDetected: true });
  } finally {
    db.close();
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
