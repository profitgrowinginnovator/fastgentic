// Local operator provides independent test identities and fictitious attestations.
import assert from "node:assert/strict";
import { createHash, generateKeyPairSync } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import { prepare, host } from "./session.mjs";
import { accept, consent, dossier } from "./legal-authority.mjs";
import { write } from "../../travel/runtime.mjs";
process.umask(0o077);
const work = mkdtempSync(join(tmpdir(), "fg-settlement-")),
  dir = join(work, "coordinator");
const base = { case_id: "FG-CONV-001", revision: 1 };
const hash = (s) => createHash("sha256").update(s).digest("hex");
async function run(actor, route, body = {}) {
  let r = await host(dir, "run", actor, route, "coordinator." + route + "@1", {
    ...base,
    ...body,
  });
  for (let i = 0; i < 16 && r.status === "runnable"; i++)
    r = await host(dir, "resume", actor, r.execution);
  if (r.status !== "completed") throw Error("Execution failed: " + r.failure);
  console.log(route, r.execution);
  return JSON.parse(r.output_json);
}
const receipt = (actor, route) =>
  run(actor, route, { evidence: hash("fixture-report/" + route) });
const denied = async (promise) => assert.rejects(promise, /conflict|denied/i);
try {
  await prepare(dir);
  await denied(receipt("estate_agent", "release_keys"));
  await denied(receipt("coordinator", "exchange"));
  await denied(receipt("buyer_lawyer", "seller_legal"));
  await denied(receipt("buyer_lawyer", "buyer_legal"));
  const ledger = {
    lender: 50000000,
    buyer: 12700000,
    deposit: 6250000,
    fees: 200000,
    redemption: 40000000,
    proceeds: 22500000,
  };
  await denied(
    run("settlement_clerk", "reconcile", { ...ledger, proceeds: 1 }),
  );
  await run("settlement_clerk", "reconcile", ledger);
  await run("coordinator", "set_date", { due_day: 32 });
  const pairs = Object.fromEntries(
    ["buyer", "seller"].map((role) => [role, generateKeyPairSync("ed25519")]),
  );
  write(
    join(dir, "legal-keys.json"),
    Object.fromEntries(
      Object.entries(pairs).map(([role, pair]) => [
        role,
        {
          actor: role + "-lawyer",
          case_id: base.case_id,
          enabled: true,
          publicKey: pair.publicKey.export({ type: "spki", format: "pem" }),
        },
      ]),
    ),
  );
  for (const role of ["buyer", "seller"]) {
    const evidence = hash("fixture-report/" + role);
    const digest = dossier(base.case_id, base.revision, 32, ledger, evidence);
    const signed = consent(
      role,
      role + "-lawyer",
      base.case_id,
      base.revision,
      32,
      digest,
      pairs[role].privateKey,
    );
    await denied(accept(dir, { ...signed, due_day: 34 }, evidence));
    await denied(accept(dir, signed, hash("different firm dossier")));
    const saved = await accept(dir, signed, evidence);
    assert.deepEqual(await accept(dir, signed, evidence), saved);
  }
  await receipt("coordinator", "exchange");
  await denied(receipt("coordinator", "withdraw"));
  await denied(receipt("coordinator", "complete"));
  await denied(run("clock", "date_reached", { clock_day: 31 }));
  await run("clock", "date_reached", { clock_day: 32 });
  await denied(receipt("coordinator", "complete"));
  await receipt("funds_verifier", "confirm_funds");
  for (const msg of ["changed account", "second changed account"]) {
    const alert = hash(msg),
      verification = hash("independent callback/" + msg);
    await run("risk_officer", "report_fraud", { alert });
    await denied(receipt("coordinator", "complete"));
    await denied(run("risk_officer", "verify_payee", { alert, verification }));
    await run("independent_verifier", "verify_payee", { alert, verification });
  }
  await receipt("coordinator", "complete");
  const keys = await receipt("estate_agent", "release_keys");
  assert.deepEqual(await receipt("estate_agent", "release_keys"), keys);
  await receipt("registrar", "register");
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db
        .prepare(
          "SELECT count(*) AS n FROM completion_event WHERE event='keys_released'",
        )
        .get().n,
      1,
    );
    assert.equal(
      db
        .prepare(
          "SELECT count(*) AS n FROM payment_hold WHERE verification IS NOT NULL",
        )
        .get().n,
      2,
    );
  } finally {
    db.close();
  }
  console.log(
    "Simulated completion, two independent fraud holds and one key release verified.",
  );
} finally {
  rmSync(work, { recursive: true, force: true });
}
