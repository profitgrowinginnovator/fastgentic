import { publishResponseTask } from "./publish-response-task.mjs";
import { recoverResponse } from "./recover-response.mjs";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { DatabaseSync } from "node:sqlite";
import { host } from "../conveyancing/deploy.mjs";
import { approvedReviewEnquiries } from "../conveyancing/portal/enquiry-delivery.mjs";
const [buyer, source, task, seller, approval, choice] = process.argv.slice(2);
if (
  !approval ||
  !["accept", "reopen", "cancel-before", "cancel-after"].includes(choice)
)
  throw Error(
    "Supply BUYER_RECEIVER BUYER_REVIEW_WORKSPACE ORIGINAL_REVIEW SELLER_WORKSPACE AUTHORISATION_EXECUTION accept|reopen",
  );
const evidence = approvedReviewEnquiries(source, task);
const subject = evidence.enquiries.find(
  (e) => e.subject === "extension-certificate",
)?.subject;
assert.ok(subject);
const key = {
  case_id: evidence.case_id,
  review_task: task,
  subject,
  revision: 3,
};
const advance = async (state) => {
  for (let n = 0; n < 12 && state.status === "runnable"; n++)
    state = await host(buyer, "resume", "evidence_engine", state.execution);
  return state;
};
const start = await advance(
  await host(
    buyer,
    "run",
    "evidence_engine",
    "review_evidence",
    "buyerlegal.review_evidence@1",
    key,
  ),
);
assert.equal(start.subscription, "evidence_arrived", JSON.stringify(start));
const id = start.execution;
assert.equal(
  (await recoverResponse(buyer, id)).subscription,
  "evidence_arrived",
);
const sender = fileURLToPath(new URL("seller-response.mjs", import.meta.url));
const transfer = async () => {
  const serve = async () => {
    for (let n = 0; n < 2; n++) {
      const r = await host(buyer, "run", "a2a_peer", "a2a", "adapter.a2a@1", {
        listen: "127.0.0.1:49542",
      });
      assert.equal(r.status, "completed");
    }
  };
  const work = serve();
  const rpc = promisify(execFile)(
    process.execPath,
    [sender, seller, approval, join(buyer, "seller-peer.json")],
    { timeout: 100000 },
  );
  const [, response] = await Promise.all([work, rpc]);
  return JSON.parse(response.stdout);
};
if (choice.startsWith("cancel-")) {
  const arrived = choice === "cancel-after" ? await transfer() : null;
  await assert.rejects(
    host(buyer, "cancel", "a2a_peer", id, String(start.revision)),
    /denied/i,
  );
  await host(buyer, "cancel", "evidence_engine", id, String(start.revision));
  assert.equal((await recoverResponse(buyer, id)).status, "cancelled");
  if (arrived) assert.deepEqual(await transfer(), arrived);
  else await assert.rejects(transfer(), /Invocation failed/);
  assert.equal((await recoverResponse(buyer, id)).status, "cancelled");
  const ledger = new DatabaseSync(
    join(buyer, ".fastgentic/fixture/sql/business.sqlite"),
    { readOnly: true },
  );
  try {
    const row = ledger
      .prepare(
        "SELECT execution,cancelled,response_id,decision FROM evidence_review WHERE case_id=? AND review_task=? AND subject=? AND revision=?",
      )
      .get(key.case_id, task, subject, key.revision);
    assert.equal(row.execution, id);
    assert.equal(row.cancelled, 1);
    assert.equal(row.response_id, arrived ? approval : null);
    assert.equal(row.decision, null);
    console.log(
      "Buyer cancellation",
      choice,
      "fenced execution",
      id,
      arrived
        ? "and retained the committed seller response"
        : "and rejected the late seller response",
      "without a human decision.",
    );
  } finally {
    ledger.close();
  }
} else {
  const first = await transfer();
  assert.deepEqual(await transfer(), first);
  const response = await host(
    buyer,
    "run",
    "reviewer",
    "read_evidence",
    "buyerlegal.read_evidence@1",
    key,
  );
  assert.equal(response.status, "completed");
  const result = JSON.parse(response.output_json);
  assert.equal(result.response_id, approval);
  assert.equal(result.evidence, first.evidence);
  const event = (actor, revision, subscription, eventId, answer) =>
    host(buyer, "deliver", actor, id, String(revision), subscription, eventId, {
      choice: answer,
    });
  const arrival = "arrived-" + approval;
  await assert.rejects(
    event("a2a_peer", start.revision, "evidence_arrived", arrival, "received"),
    /denied/i,
  );
  const waiting = await advance(await recoverResponse(buyer, id));
  assert.equal(
    waiting.subscription,
    "evidence_decision",
    JSON.stringify(waiting),
  );
  await assert.rejects(
    event(
      "response_notifier",
      waiting.revision,
      "evidence_decision",
      "unauthorised",
      "accept",
    ),
    /denied/i,
  );
  let final;
  if (process.argv[8] === "--browser") {
    const prompt = await publishResponseTask(buyer, id);
    assert.equal(prompt.evidence, first.evidence);
    const { reviewInBrowser } = await import("./reviewer-browser.mjs");
    await reviewInBrowser(buyer, prompt, choice);
    final = await advance(await host(buyer, "resume", "evidence_engine", id));
  } else {
    final = await advance(
      await event(
        "reviewer",
        waiting.revision,
        "evidence_decision",
        "decision-" + approval,
        choice,
      ),
    );
  }
  assert.equal(final.status, "completed", JSON.stringify(final));
  assert.deepEqual(JSON.parse(final.output_json), {
    ...result,
    decision: choice,
  });
  assert.deepEqual(await transfer(), first);
  assert.equal((await recoverResponse(buyer, id)).status, "completed");
  const db = new DatabaseSync(
    join(buyer, ".fastgentic/fixture/sql/business.sqlite"),
    { readOnly: true },
  );
  try {
    const rows = db
      .prepare(
        "SELECT review_task,response_id,evidence,decision FROM evidence_review WHERE case_id=? AND subject=? AND revision=?",
      )
      .all(key.case_id, subject, key.revision);
    assert.equal(rows.length, 1);
    assert.equal(rows[0].decision, choice);
    assert.equal(rows[0].response_id, approval);
    assert.equal(rows[0].review_task, task);
    assert.equal(rows[0].evidence, first.evidence);
  } finally {
    db.close();
  }
  console.log(
    "Buyer execution",
    id,
    "waited for seller authorisation",
    approval,
    "and resumed after replacement; assigned reviewer chose",
    choice,
    "for review",
    task,
    "with one persisted response after late redelivery.",
  );
}
