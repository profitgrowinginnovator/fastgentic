// Independent SDK client for two concurrently installed synthetic sales.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { verifyReceipt } from "./house-signature-proofs.mjs";
import { verifyDelivery } from "./house-auto-delivery.mjs";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  verifyJournalRevocation,
  verifyPrivateOffer,
} from "./journal-revocation.mjs";
import {
  FastgenticClient,
  FastgenticError,
} from "../packages/client/dist/index.js";

const session = process.argv[2];
const read = (name) => readFileSync(join(session, name), "utf8").trim();
const { ports } = JSON.parse(read("website-launch.json"));
const endpoint = "http://127.0.0.1:" + ports.website;
const start = process.env.FASTGENTIC_BEFORE_RESTART === "1";
// Only the disposable upgrade fixture may create test signatures. On
// recovery verify retained proofs offline, never replay either action.
const signed = process.env.FASTGENTIC_TEST_SIGNED_UPGRADE === "1";
const receiver = join(session, "workspace/receiver");
const rechecking = process.env.FASTGENTIC_VERIFY_RETAINED_PROOFS === "1";
if (rechecking) assert(signed && !start);
const checkpoint = "browser-checkpoint.json";
const prior = start ? [] : JSON.parse(read(checkpoint));
const decline = process.env.FASTGENTIC_TEST_DECLINE === "1";
if (process.env.FASTGENTIC_TEST_PRICE_CHECK === "1")
  await import("./house-upgrade-assets.mjs");
const revisedDigest =
  process.env.FASTGENTIC_TEST_PRICE_CHECK === "1"
    ? createHash("sha256")
        .update(
          readFileSync(
            join(process.env.FASTGENTIC_NEXT_PACKAGE, "application.wasm"),
          ),
        )
        .digest("hex")
    : undefined;
const schemaUpgrade = process.env.FASTGENTIC_TEST_SCHEMA_UPGRADE === "1";
if (schemaUpgrade) assert(revisedDigest);
const reviews = [
  ["buyer_conveyancer", "seller_conveyancer", "lender"],
  ["seller_conveyancer", "buyer_conveyancer", "fixtures"],
  ["buyer", "seller"],
  ["seller", "buyer"],
];
if (!start)
  assert.deepEqual(
    prior.map(([actor]) => actor),
    reviews.map(([actor]) => actor),
  );
async function advance(client, state) {
  for (let i = 0; i < 8 && state.status === "runnable"; i++)
    state = await client.resume(state.execution, undefined, state.revision);
  return state;
}
if (!rechecking) {
  for (const [index, [actor, peer, document_id]] of reviews.entries()) {
    const invitation = read("credentials/website/" + actor);
    const client = new FastgenticClient({
      endpoint,
      allowLocalHttp: true,
      getAccessToken: async () => {
        const response = await fetch(endpoint + "/local-access-token", {
          method: "POST",
          redirect: "error",
          headers: {
            "Content-Type": "application/json",
            Authorization: "Bearer " + invitation,
          },
          body: "{}",
          signal: AbortSignal.timeout(30000),
        });
        assert.equal(response.status, 200);
        return (await response.json()).access_token;
      },
    });
    let id;
    if (start) {
      const result = await advance(
        client,
        await client.invoke({
          application: "matter_portfolio",
          capability: document_id ? "review" : "price_review",
          input: document_id
            ? { case_id: "CASE-01", document_id, revision: 1 }
            : { case_id: "CASE-01", revision: 2, price_pence: 62500000 },
        }),
      );
      assert.equal(result.status, "waiting");
      id = result.execution;
    } else id = prior[index][1];
    let view = await client.presentation(id);
    const check = !document_id && view.applicationDigest === revisedDigest;
    assert.deepEqual(
      view.actions.map((a) => a.label).sort(),
      document_id
        ? ["Record document review"]
        : check
          ? ["Confirm price details"]
          : ["Accept revised offer", "Decline revised offer"],
    );
    if (schemaUpgrade && !document_id)
      assert.equal(
        JSON.stringify(view).includes(
          "Confirm the lender letter and fixtures schedule match this offer",
        ),
        check,
      );
    assert.match(view.applicationDigest, /^[0-9a-f]{64}$/);
    const other = read("credentials/website/" + peer);
    await verifyPrivateOffer(endpoint, invitation, other, id);
    if (!start) await verifyJournalRevocation(endpoint, invitation, other, id);
    if (start) prior.push([actor, id, view.applicationDigest]);
    else {
      assert.equal(view.applicationDigest, prior[index][2]);
      // A synthetic race between two independently authorised requests.
      // Never retry if the result of either submission is unknown.
      const action = (label) =>
        client.performPresentationAction(
          id,
          view.actions.find((entry) => entry.label === label).reference,
        );
      if (check) {
        const initial = view.actions[0].reference;
        const decision = await advance(
          client,
          await action("Confirm price details"),
        );
        assert.equal(decision.status, "waiting");
        assert.equal(decision.execution, id);
        view = await client.presentation(id);
        assert.equal(view.applicationDigest, revisedDigest);
        assert.deepEqual(view.actions.map((a) => a.label).sort(), [
          "Accept revised offer",
          "Decline revised offer",
        ]);
        await assert.rejects(
          () => client.performPresentationAction(id, initial),
          (error) => error instanceof FastgenticError && error.status === 422,
        );
        console.log(
          "Verified additional price check and rejected replay",
          actor,
        );
      }
      const rejecting = decline && actor === "seller";
      const claim = () =>
        action(
          document_id
            ? "Record document review"
            : rejecting
              ? "Decline revised offer"
              : "Accept revised offer",
        );
      const attempts = await Promise.allSettled([claim(), claim()]);
      const winners = attempts.filter(
        (result) => result.status === "fulfilled",
      );
      const rejected = attempts.filter(
        (result) => result.status === "rejected",
      );
      assert.equal(winners.length, 1);
      assert.equal(rejected.length, 1);
      const stale = (error) =>
        error instanceof FastgenticError && error.status === 422;
      assert.ok(
        stale(rejected[0].reason),
        "unexpected loser status " + rejected[0].reason.status,
      );
      const completed = await advance(client, winners[0].value);
      assert.equal(completed.execution, id);
      assert.equal(completed.status, "completed");
      await assert.rejects(claim, stale);
      if (!document_id)
        await assert.rejects(
          () =>
            action(
              rejecting ? "Accept revised offer" : "Decline revised offer",
            ),
          stale,
        );
      console.log(
        "Rejected unassigned participant, concurrent loser and stale approval",
        actor,
      );
    }
  }
}
if (signed && !start && !rechecking)
  execFileSync(
    process.execPath,
    [
      fileURLToPath(new URL("./house-signing.mjs", import.meta.url)),
      session,
      join(session, "signed-review"),
      "prepared",
      receiver,
      endpoint,
    ],
    {
      stdio: "inherit",
      timeout: 360000,
      env: { ...process.env, TEST_JOURNAL_DISCONNECT: "1" },
    },
  );
assert.equal(new Set(prior.map(([, id]) => id)).size, reviews.length);
const db = new DatabaseSync(
  join(session, "workspace/project/sql/business.sqlite"),
  { readOnly: true },
);
try {
  // Compare both historical and JSON-created sessions before and after
  // the release switch. Never run the new initializer on a retained case.
  const batches = JSON.parse(
    readFileSync(
      new URL("./fixtures/house-review/enrolment.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(
    batches.map(({ table }) => table),
    ["participant", "settlement", "clearance_plan"],
  );
  for (const { table, rows } of batches) {
    const persisted = db
      .prepare("SELECT * FROM " + table + " ORDER BY rowid")
      .all();
    assert.deepEqual(
      persisted.map((row) => ({ ...row })),
      rows,
      table,
    );
  }
  console.log("Verified retained participant, settlement and clearance rows");
  const proposal = JSON.parse(
    readFileSync(
      new URL("./fixtures/house-review/proposal.json", import.meta.url),
      "utf8",
    ),
  );
  const { case_id, revision, price_pence } = proposal.offer;
  const offers = db
    .prepare(
      "SELECT price_pence,status FROM offer WHERE case_id=? AND revision=?",
    )
    .all(case_id, revision);
  assert.equal(offers.length, 1);
  assert.equal(offers[0].price_pence, price_pence);
  if (start) assert.equal(offers[0].status, "proposed");
  const assignments = db
    .prepare("SELECT * FROM signature_assignment ORDER BY task")
    .all();
  const dispatch = db
    .prepare("SELECT task FROM signature_dispatch ORDER BY task")
    .all();
  assert.deepEqual(
    dispatch.map((r) => r.task),
    proposal.documents.map((d) => d.task).sort(),
  );
  assert.equal(assignments.length, 2);
  for (const row of assignments) {
    assert.equal(row.case_id, case_id);
    assert.equal(row.revision, revision);
    assert.equal(row.author, proposal.author);
    assert.equal(row.peer, proposal.peer);
    assert.equal(row.revoked, 0);
    assert.ok(row.expires_ms > Date.now());
    assert.equal(
      row.task,
      proposal.documents.find((d) => d.format === row.format)?.task,
    );
    for (const version of ["original", "reviewed"]) {
      const folder = row.format === "docx" ? "buyerlegal" : "signing";
      const bytes = readFileSync(
        new URL(
          "../../examples/house-buying/" +
            folder +
            "/documents/" +
            version +
            "." +
            row.format,
          import.meta.url,
        ),
      );
      assert.equal(
        row[version],
        createHash("sha256").update(bytes).digest("hex"),
      );
    }
  }
  const pin = createHash("sha256")
    .update(JSON.stringify({ assignments, dispatch }))
    .digest("hex");
  if (start)
    writeFileSync(join(session, "assignment-pin"), pin, {
      flag: "wx",
      mode: 0o600,
    });
  else assert.equal(read("assignment-pin"), pin);
  console.log(
    "Verified signature subjects, digest pins and original deadlines",
  );
  if (signed && !start) {
    const signers = JSON.parse(read("workspace/project/public-signers.json"));
    assert.deepEqual(
      signers.map((a) => a.subject.format),
      ["docx", "pmd"],
    );
    const receipts = db.prepare(
      "SELECT proof,digest FROM signature_receipt WHERE task=? AND actor=?",
    );
    const proofs = signers.map((a) => {
      const author = receipts.get(a.subject.task, a.author);
      const peer = receipts.get(a.subject.task, a.peer);
      verifyReceipt(a, "peer", peer, author);
      verifyDelivery(
        receiver,
        a,
        db,
        join(session, "workspace/project/dispatch/receiver-key"),
      );
      const stale = structuredClone(a);
      stale.subject.original = stale.subject.reviewed;
      assert.throws(
        () => verifyReceipt(stale, "peer", peer, author),
        assert.AssertionError,
      );
      return [author.digest, peer.digest];
    });
    const pin = JSON.stringify(proofs);
    if (!rechecking)
      writeFileSync(join(session, "proof-pin"), pin, {
        flag: "wx",
        mode: 0o600,
      });
    else assert.equal(read("proof-pin"), pin);
    console.log(
      "Verified both detached signature pairs and independent acknowledgments",
    );
  }
  if (schemaUpgrade) {
    const revised = prior[0][2] === revisedDigest;
    const columns = db
      .prepare("PRAGMA table_info(matter_offer_decision)")
      .all();
    assert.equal(
      columns.some((c) => c.name === "policy_version"),
      revised,
    );
    if (revised && !start)
      assert.deepEqual(
        db
          .prepare(
            "SELECT policy_version FROM matter_offer_decision WHERE case_id='CASE-01' AND revision=2",
          )
          .all()
          .map((r) => r.policy_version),
        ["documents-v2", "documents-v2"],
      );
    console.log(
      "Verified retained decision schema",
      revised ? "documents-v2" : "original",
    );
  }
  const votes = db
    .prepare(
      "SELECT actor,perspective,decision,revision,price_pence FROM matter_offer_decision WHERE tenant='local' AND case_id='CASE-01' ORDER BY actor",
    )
    .all()
    .map((row) => Object.values(row));
  assert.deepEqual(
    votes,
    start
      ? []
      : ["buyer", "seller"].map((actor) => [
          actor,
          actor,
          decline && actor === "seller" ? "decline_price" : "accept_price",
          2,
          62500000,
        ]),
  );
  const events = db
    .prepare(
      "SELECT revision,price_pence,event FROM case_event WHERE case_id='CASE-01' AND revision=2 AND event IN ('offer_accepted','offer_declined')",
    )
    .all()
    .map((row) => Object.values(row));
  assert.deepEqual(
    events,
    start ? [] : [[2, 62500000, decline ? "offer_declined" : "offer_accepted"]],
  );
  assert.deepEqual(
    db
      .prepare(
        "SELECT revision,price_pence FROM offer WHERE case_id='CASE-01' AND status='accepted'",
      )
      .all()
      .map((row) => Object.values(row)),
    start || decline ? [[1, 63500000]] : [[2, 62500000]],
  );
  if (!start)
    console.log(
      "Verified one revised offer outcome",
      decline ? "declined" : "accepted",
    );
} finally {
  db.close();
}
if (start)
  writeFileSync(join(session, checkpoint), JSON.stringify(prior), {
    flag: "wx",
    mode: 0o600,
  });
console.log(
  "Two firm reviews and two revised offer decisions",
  start ? "waiting" : "completed",
);
