import assert from "node:assert/strict";
import { createPrivateKey } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { signInstruction } from "./instruction-browser-check.mjs";
import { relayInstruction } from "./instruction-relay.mjs";
if (!process.argv[2])
  throw Error(
    "Supply a private visitor after estate intake and before instructions",
  );
const root = resolve(process.argv[2]),
  sale = join(root, "sale");
mkdirSync(join(root, "instructions"), { recursive: true, mode: 0o700 });
const db = new DatabaseSync(join(sale, "coordinator/sql/business.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(db.prepare("SELECT count(*) n FROM participant").get().n, 0);
  for (const role of ["buyer", "seller"]) {
    const key = createPrivateKey({
      key: readFileSync(join(sale, "credentials", role + ".pk8")),
      type: "pkcs8",
      format: "der",
    });
    const envelope = await signInstruction(sale, role, 31, 35, key);
    const dest = join(root, "instructions", role + "-instruction.json");
    writeFileSync(dest, JSON.stringify({ ...envelope, latest: 36 }), {
      mode: 0o600,
    });
    await assert.rejects(relayInstruction(root, role), /Denied instruction/);
    writeFileSync(dest, JSON.stringify(envelope));
    assert.equal((await relayInstruction(root, role)).actor, envelope.actor);
    assert.equal(await relayInstruction(root, role), undefined);
  }
  const rows = db
    .prepare("SELECT role,earliest,latest FROM participant ORDER BY role")
    .all();
  assert.deepEqual(
    rows.map((r) => [r.role, r.earliest, r.latest]),
    [
      ["buyer", 31, 35],
      ["seller", 31, 35],
    ],
  );
  console.log(
    "Both browser instructions recorded through public CLI; tampering rejected and replay preserved two rows",
    JSON.stringify(rows),
  );
} finally {
  db.close();
}
