import { read, write } from "../../travel/runtime.mjs";
// Resume the same visitor's browser journey after both firms have verified their evidence.
import assert from "node:assert/strict";
import { createPrivateKey, createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { pinVisitorRequest } from "./firm-dossier.mjs";
import { signExchange, recordExchange } from "./exchange-browser-check.mjs";
import { relayAuthority } from "./authority-relay.mjs";
import {
  completionAction,
  paymentSafetyAction,
} from "./completion-browser-check.mjs";
import { checkHandover } from "./handover-check.mjs";
if (!process.argv[2])
  throw Error(
    "Supply the same private visitor directory used for intake and price review",
  );
const root = resolve(process.argv[2]),
  sale = join(root, "sale"),
  shots = join(sale, "screenshots");
mkdirSync(shots, { recursive: true });
const db = new DatabaseSync(join(sale, "coordinator/sql/business.sqlite"), {
  readOnly: true,
});
try {
  const base = ["FG-CONV-001", 2],
    row = (query, ...args) => db.prepare(query).get(...base, ...args);
  const event = (name) =>
    row(
      "SELECT evidence FROM completion_event WHERE case_id=? AND revision=? AND event=?",
      name,
    );
  assert.equal(
    row("SELECT price_pence FROM active_deal WHERE case_id=? AND revision=?")
      .price_pence,
    61500000,
  );
  for (const role of ["buyer", "seller"]) {
    const request = await pinVisitorRequest(root, role, 2);
    assert.equal(request.due_day, 32);
    const path = join(root, "instructions", role + "-exchange-authority.json");
    const previous = existsSync(path) ? read(path) : undefined;
    const renewal = Boolean(
      request.proposal_id &&
      previous &&
      previous.expiry <= Date.now() &&
      !event("exchanged"),
    );
    if (!previous || renewal) {
      const key = createPrivateKey({
        key: readFileSync(join(sale, "credentials", role + "-lawyer.pk8")),
        format: "der",
        type: "pkcs8",
      });
      const signed = await signExchange(sale, shots, request, key);
      write(path, signed);
    }
    if (request.proposal_id) {
      const { relayReadiness } =
        await import("../../federation/relay-readiness.mjs");
      const peer = role === "buyer" ? "seller" : "buyer";
      const office = join(root, peer === "buyer" ? "funding" : "seller");
      const ackFile = join(root, "instructions", role + "-peer-ack.json");
      if (!existsSync(ackFile) || renewal) {
        if (!renewal) {
          await relayAuthority(root, role);
          assert.equal(
            row(
              "SELECT 1 FROM shared_fact WHERE case_id=? AND revision=? AND kind=?",
              role + "_legal",
            ),
            undefined,
          );
        }
        write(
          ackFile,
          await relayReadiness(office, peer, read(path).peer_readiness),
        );
      }
    }
    await relayAuthority(root, role);
    assert.equal(
      row(
        "SELECT evidence FROM shared_fact WHERE case_id=? AND revision=? AND kind=?",
        role + "_legal",
      ).evidence,
      request.dossier,
    );
    console.log("Verified legal authority", role, request.dossier);
  }
  if (!event("exchanged")) await recordExchange(sale, shots, true);
  assert.ok(event("exchanged"));
  const act = (...args) => completionAction(sale, ...args, shots);
  if (
    !row(
      "SELECT reached FROM completion_calendar WHERE case_id=? AND revision=?",
    ).reached
  )
    await act(
      "clock",
      "Current case day",
      "32",
      "Advance demo case day",
      "Demo completion clock",
    );
  if (
    !row(
      "SELECT evidence FROM shared_fact WHERE case_id=? AND revision=? AND kind='confirmed_funds'",
    )
  )
    await act(
      "funds_verifier",
      "Independent payment reference",
      "Synthetic independent payment confirmation",
      "Confirm receipt of funds",
      "Funds verification",
    );
  if (!event("completed")) {
    const reference = "Synthetic suspicious account change";
    const alert = createHash("sha256").update(reference).digest("hex");
    let hold = row(
      "SELECT verification FROM payment_hold WHERE case_id=? AND revision=? AND alert=?",
      alert,
    );
    if (!hold) {
      await paymentSafetyAction(sale, "risk_officer", reference, null, shots);
      hold = row(
        "SELECT verification FROM payment_hold WHERE case_id=? AND revision=? AND alert=?",
        alert,
      );
    }
    assert.ok(hold);
    if (!hold.verification) {
      await completionAction(
        sale,
        "coordinator",
        "Completion reference",
        "Blocked synthetic completion",
        "Record completion",
        "Completion",
        shots,
        false,
      );
      assert.ok(!event("completed"));
      await paymentSafetyAction(
        sale,
        "independent_verifier",
        reference,
        "Synthetic independent callback",
        shots,
      );
      assert.ok(
        row(
          "SELECT verification FROM payment_hold WHERE case_id=? AND revision=? AND alert=?",
          alert,
        ).verification,
      );
      console.log(
        "Browser payment hold blocked completion until independent verification",
      );
    }
    await checkHandover(sale, shots, "pending", 2);
    await act(
      "coordinator",
      "Completion reference",
      "Willow confirmed settlement",
      "Record completion",
      "Completion",
    );
  }
  if (!event("keys_released")) await checkHandover(sale, shots, "completed", 2);
  await checkHandover(sale, shots, "recovered", 2);
  if (!event("registered"))
    await act(
      "registrar",
      "Registration reference",
      "Willow demo registration",
      "Record title registration",
      "Title registration",
    );
  for (const name of [
    "exchanged",
    "completed",
    "keys_released",
    "registered",
  ]) {
    assert.ok(event(name));
    console.log(name, event(name).evidence);
  }
} finally {
  db.close();
}
