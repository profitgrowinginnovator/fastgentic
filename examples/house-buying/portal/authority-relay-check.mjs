// Requires a synthetic private visitor with both availability instructions and reconciled revision 1.
import assert from "node:assert/strict";
import { createHash, createPrivateKey } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { pinRequest, relayAuthority } from "./authority-relay.mjs";
import { invokeDelivery } from "./invoke-delivery.mjs";
import { signExchange } from "./exchange-browser-check.mjs";
if (!process.argv[2])
  throw Error(
    "Supply an isolated visitor with an instructed original offer and a reconciled ledger",
  );
const root = resolve(process.argv[2]),
  sale = join(root, "sale"),
  dir = join(sale, "coordinator");
const case_id = "FG-CONV-001",
  revision = 1;
mkdirSync(join(root, "instructions"), { mode: 0o700, recursive: true });
const shots = join(root, "authority-screens");
mkdirSync(shots, { mode: 0o700, recursive: true });
for (const role of ["buyer", "seller"]) {
  await invokeDelivery(dir, "coordinator", role, role + "_suggest_date", {
    case_id,
    revision,
    previous: 0,
    day: 32,
  });
}
for (const role of ["buyer", "seller"]) {
  // Qualified independently here with synthetic dossier bytes. The full settlement test supplies verified firm evidence.
  const evidence = createHash("sha256")
    .update("qualification report " + role)
    .digest("hex");
  const request = pinRequest(dir, role, revision, evidence);
  assert.throws(
    () => pinRequest(dir, role, revision, "b".repeat(64)),
    /different firm dossier/,
  );
  const key = createPrivateKey({
    key: readFileSync(join(sale, "credentials", role + "-lawyer.pk8")),
    format: "der",
    type: "pkcs8",
  });
  const v = await signExchange(sale, shots, request, key);
  const file = join(root, "instructions", role + "-exchange-authority.json");
  const submit = (body) =>
    writeFileSync(file, JSON.stringify(body), { mode: 0o600 });
  submit({ ...v, signature: "invalid" });
  await assert.rejects(relayAuthority(root, role), /Denied/);
  submit(v);
  const result = await relayAuthority(root, role);
  assert.equal(result.evidence, request.dossier);
  assert.equal(await relayAuthority(root, role), undefined);
  console.log(
    role,
    "exchange authority recorded once",
    result.kind,
    result.evidence,
  );
}
const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
  readOnly: true,
});
try {
  assert.equal(
    db
      .prepare(
        "SELECT count(*) n FROM shared_fact WHERE case_id=? AND revision=? AND kind IN ('buyer_legal','seller_legal')",
      )
      .get(case_id, revision).n,
    2,
  );
  assert.equal(
    db
      .prepare(
        "SELECT count(*) n FROM exchange_ready WHERE case_id=? AND revision=?",
      )
      .get(case_id, revision).n,
    1,
  );
} finally {
  db.close();
}
