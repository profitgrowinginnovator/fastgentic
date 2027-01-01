import assert from "node:assert/strict";
import { generateKeyPairSync } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { read, write } from "../../travel/runtime.mjs";
import {
  advance,
  deliver,
  host,
  makeDecision,
  open,
  prepare,
  provision,
} from "./session.mjs";
import { propose, receive } from "./proposal.mjs";
process.umask(0o077);
const work = mkdtempSync(join(tmpdir(), "fg-consent-")),
  dir = join(work, "case");
const [buyer, seller] = Array.from({ length: 2 }, () =>
  generateKeyPairSync("ed25519"),
);
const pub = (k) => k.publicKey.export({ type: "spki", format: "pem" });
try {
  await prepare(dir);
  assert.throws(
    () => provision(dir, { buyer: pub(buyer), seller: pub(buyer) }),
    /distinct/,
  );
  provision(dir, { buyer: pub(buyer), seller: pub(seller) });
  const sender = generateKeyPairSync("ed25519");
  write(join(dir, "proposal-authority.json"), {
    source: "buyer-firm",
    case_id: "FG-CONV-001",
    enabled: true,
    key: pub(sender),
  });
  const envelope = await propose(
    join(work, "buyer"),
    sender.privateKey,
    "FG-CONV-001",
    1,
    61500000,
  );
  await assert.rejects(
    receive(dir, { ...envelope, price_pence: 1 }),
    /Unauthorised proposal/,
  );
  const received = await receive(dir, envelope);
  assert.deepEqual(await receive(dir, envelope), received);
  console.log("Received buyer-firm proposal", envelope.execution, received);
  const first = await advance(dir, await open(dir));
  console.log("First checkpoint", first);
  assert.equal(first.subscription, "buyer_acceptance");
  const decline = makeDecision("buyer", first, "decline", buyer.privateKey);
  await deliver(dir, decline);
  assert.equal(
    (await advance(dir, await host(dir, "resume", "engine", first.execution)))
      .status,
    "failed",
  );
  const state = await advance(dir, await open(dir));
  assert.equal(state.subscription, "buyer_acceptance");
  const vote = makeDecision("buyer", state, "accept", buyer.privateKey);
  await assert.rejects(
    deliver(dir, { ...vote, price_pence: 2 }),
    /Unauthorised/,
  );
  await assert.rejects(
    deliver(dir, makeDecision("buyer", state, "accept", seller.privateKey)),
    /Unauthorised/,
  );
  await assert.rejects(
    deliver(
      dir,
      makeDecision("buyer", state, "accept", buyer.privateKey, Date.now() - 1),
    ),
    /Unauthorised/,
  );
  const actors = read(join(dir, "actors.json"));
  actors.buyer.enabled = false;
  write(join(dir, "actors.json"), actors);
  await assert.rejects(deliver(dir, vote), /Unauthorised/);
  actors.buyer.enabled = true;
  write(join(dir, "actors.json"), actors);
  const accepted = await deliver(dir, vote);
  assert.deepEqual(await deliver(dir, vote), accepted);
  const second = await advance(
    dir,
    await host(dir, "resume", "engine", state.execution),
  );
  console.log("Second checkpoint", second);
  assert.equal(second.subscription, "seller_acceptance");
  const pending = () => {
    const journal = new DatabaseSync(join(dir, "state/executions.sqlite"), {
      readOnly: true,
    });
    try {
      const row = journal
        .prepare("SELECT record FROM executions WHERE tenant=? AND id=? AND status='Waiting'")
        .get("local", second.execution);
      assert.ok(row);
      const record = JSON.parse(row.record);
      assert.equal(record.subscription, second.subscription);
      assert.equal(record.revision, second.revision);
      return row.record;
    } finally {
      journal.close();
    }
  };
  const before = pending();
  await assert.rejects(
    host(
      dir,
      "deliver",
      "buyer",
      state.execution,
      String(second.revision),
      "seller_acceptance",
      "wrong-actor",
      { choice: "accept" },
    ),
    // The host redacts unauthorized subscription lookups.
    (error) =>
      error.code === 1 &&
      /^(?:Denied|event delivery unavailable)$/i.test(error.stderr.trim()),
  );
  assert.equal(pending(), before);
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  const count = () =>
    db.prepare("select count(*) AS n from case_event").get().n;
  try {
    assert.equal(count(), 0);
    const consent = makeDecision("seller", second, "accept", seller.privateKey);
    await deliver(dir, consent);
    const done = await advance(
      dir,
      await host(dir, "resume", "engine", state.execution),
    );
    assert.equal(done.status, "completed", JSON.stringify(done));
    assert.equal(count(), 1);
    const evidence = new DatabaseSync(join(dir, "signed-decisions.sqlite"), {
      readOnly: true,
    });
    try {
      assert.equal(
        evidence
          .prepare(
            "select count(*) as n from decision where execution=? and receipt is not null",
          )
          .get(state.execution).n,
        2,
      );
    } finally {
      evidence.close();
    }
    assert.deepEqual(
      db
        .prepare("select status from offer order by revision")
        .all()
        .map((r) => r.status),
      ["superseded", "accepted"],
    );
    console.log(
      "Accepted after two distinct signatures",
      done.execution,
      done.revision,
    );
  } finally {
    db.close();
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
