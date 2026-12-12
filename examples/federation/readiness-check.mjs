// Exercise the signed receiver with separate synthetic clients and solicitor identities.
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";
import { createPrivateKey, sign, randomUUID, createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { host } from "../house-buying/deploy.mjs";
import { read } from "../travel/runtime.mjs";
import { connectPeer } from "./peer-client.mjs";
import { clientRoles } from "./client-terms.mjs";
import { deliverReadiness } from "./deliver-readiness.mjs";
import { acknowledge } from "./acknowledge-readiness.mjs";
import { readinessMessage } from "../house-buying/coordinator/readiness-message.mjs";
import { verifyAcknowledgement } from "../house-buying/coordinator/readiness-authority.mjs";
import { consentMessage } from "../house-buying/coordinator/consent-message.mjs";
import { query } from "./price-delivery.mjs";
const [sale, buyer, seller] = process.argv.slice(2);
if (!seller)
  throw Error("Supply COORDINATOR_PORTAL NEW_PAIRED_BUYER NEW_PAIRED_SELLER");
const registry = read(join(sale, "coordinator/legal-keys.json"));
const case_id = "FG-CONV-001",
  revision = 2,
  day = 32,
  proposal_id = "local-100-100",
  price_pence = 61500000;
for (const [role, office] of [
  ["buyer", resolve(buyer)],
  ["seller", resolve(seller)],
]) {
  const peer = role === "buyer" ? "seller" : "buyer",
    app = clientRoles[role].application,
    firm = join(office, app);
  const receiptKey = readFileSync(
    join(office, "readiness-receipt.pub"),
    "utf8",
  );
  async function listen(route, address) {
    for (let i = 0; i < 2; i++) {
      const r = await host(firm, "run", route, route, "adapter.a2a@1", {
        listen: address,
      });
      assert.equal(r.status, "completed");
    }
  }
  const connection = join(office, "estate-circulation.json"),
    ready = join(office, "legal-peer.json"),
    config = read(connection);
  const circulation_id = "qualification-circulation-1";
  await Promise.all([
    (async () => {
      const send = await connectPeer(connection);
      await send(
        circulation_id,
        "fastgentic.circulated-price@1",
        case_id,
        { revision, price_pence, proposal_id },
        Date.now() + 60000,
      );
    })(),
    listen("estate_circulation", new URL(config.origin).host),
  ]);
  const local = async (route, input) => {
    const r = await host(
      firm,
      "run",
      role,
      route,
      app + "." + route + "@1",
      input,
    );
    assert.equal(r.status, "completed");
  };
  await local("instruct_estate", {
    case_id,
    revision,
    price_pence,
    proposal_id,
    circulation_id,
    decision: "accept",
  });
  const key = createPrivateKey({
    key: readFileSync(join(sale, "credentials", peer + "-lawyer.pk8")),
    type: "pkcs8",
    format: "der",
  });
  const v = {
    role: peer,
    actor: peer + "-lawyer",
    audience: "coordinator",
    case_id,
    revision,
    due_day: day,
    dossier: "1".repeat(64),
    event: randomUUID(),
    expiry: Date.now() + 120000,
  };
  const digest = createHash("sha256").update(consentMessage(v)).digest("hex");
  const document = readinessMessage(v, proposal_id, digest);
  const proof = {
    document,
    signature: sign(null, Buffer.from(document), key).toString("hex"),
  };
  const wire = async (p) => {
    const [sent, server] = await Promise.allSettled([
      deliverReadiness(p, ready),
      listen("legal_peer", new URL(read(ready).origin).host),
    ]);
    if (server.status === "rejected") throw server.reason;
    if (sent.status === "rejected") throw sent.reason;
  };
  const count = () =>
    query(
      join(firm, "sql/business.sqlite"),
      "SELECT count(*) n FROM peer_ready",
    ).n;
  assert.equal(count(), 0);
  await assert.rejects(wire(proof), /declined/);
  assert.equal(count(), 0);
  await local("share_completion_day", {
    case_id,
    revision,
    proposal_id,
    sequence: 1,
    day,
  });
  await assert.rejects(wire({ ...proof, signature: "0".repeat(128) }));
  assert.equal(count(), 0);
  await wire(proof);
  const first = acknowledge(office, role, proof);
  await wire(proof);
  assert.deepEqual(acknowledge(office, role, proof), first);
  assert.equal(count(), 1);
  v.peer_readiness = proof;
  assert.throws(() =>
    verifyAcknowledgement(v, proposal_id, registry[peer].publicKey, receiptKey),
  );
  v.peer_ack = first;
  verifyAcknowledgement(v, proposal_id, registry[peer].publicKey, receiptKey);
  assert.throws(() =>
    verifyAcknowledgement(
      { ...v, due_day: day + 1 },
      proposal_id,
      registry[peer].publicKey,
      receiptKey,
    ),
  );
  const amendment = {
    case_id,
    revision,
    proposal_id,
    sequence: 2,
    day: day + 1,
  };
  await assert.rejects(local("share_completion_day", amendment));
  assert.equal(
    query(
      join(firm, "sql/business.sqlite"),
      "SELECT max(day) day FROM client_date",
    ).day,
    day,
  );
  await delay(Math.max(0, v.expiry - Date.now() + 100));
  await local("share_completion_day", amendment);
  assert.throws(() => acknowledge(office, role, proof), /expired/);
  await assert.rejects(deliverReadiness(proof, ready), /expired/);
  console.log(
    role +
      " firm: missing date and forged signature refused; replay retained one receipt; changed date refused.",
  );
}
