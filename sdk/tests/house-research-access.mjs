// Only for disposable synthetic research profiles. Revoke the test grant last.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { FastgenticClient } from "../packages/client/dist/index.js";
const root = process.argv[2];
const project = join(root, "project");
const endpoint = readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(endpoint).hostname, "127.0.0.1");
const tokens = JSON.parse(readFileSync(join(project, "test-invitations.json")));
function client(role) {
  return new FastgenticClient({
    endpoint,
    allowLocalHttp: true,
    getAccessToken: async () => {
      const res = await fetch(endpoint + "/local-access-token", {
        method: "POST",
        redirect: "error",
        headers: {
          Authorization: "Bearer " + tokens[role],
          "Content-Type": "application/json",
        },
        body: "{}",
      });
      assert.equal(res.status, 200);
      return (await res.json()).access_token;
    },
  });
}
const actor = client("buyer_conveyancer"),
  other = client("seller_conveyancer");
const read = async (c, capability, input) => {
  let state = await c.invoke({
    application: "case_research",
    capability,
    input,
  });
  for (let n = 0; state.status === "runnable" && n < 8; n++)
    state = await c.resume(state.execution, undefined, state.revision);
  return state;
};
const key = { case_id: "CASE-01" };
const input = { ...key, revision: 1, question: "What is missing?" };
const state = new DatabaseSync(join(project, "state/executions.sqlite"), {
  readOnly: true,
});
const calls = () =>
  state
    .prepare(
      "SELECT count(*) AS n FROM effects WHERE target IN ('model-compose','collection','policy-index','policy-index-store')",
    )
    .get().n;
const before = calls();
const access = await read(other, "research_access", key);
assert.equal(access.status, "completed");
assert.equal(JSON.parse(access.output_json).research_task, "");
await assert.rejects(
  () => read(other, "research", input),
  (e) => e.status === 403,
);
for (const capability of ["draft", "research_check", "collection"]) {
  await assert.rejects(
    () => read(actor, capability, input),
    (e) => [403, 404].includes(e.status),
  );
}
for (const changes of [{ revision: 2 }, { case_id: "CASE-02" }]) {
  const denied = await read(actor, "research", { ...input, ...changes });
  assert.equal(denied.status, "failed");
  assert.equal(denied.failure, "invalid-input");
}
assert.equal(calls(), before);
if (process.argv[3] === "--revoke-fixture") {
  const db = new DatabaseSync(join(project, "sql/business.sqlite"));
  try {
    assert.equal(
      db.prepare("SELECT address FROM sale WHERE case_id='CASE-01'").get()
        .address,
      "18 Willow Avenue",
    );
    const pause = async () => {
      const pending = await actor.invoke({
        application: "case_research",
        capability: "research",
        input,
      });
      assert.equal(pending.status, "runnable");
      assert.ok(!pending.output_json);
      return () => actor.resume(pending.execution, undefined, pending.revision);
    };
    const resumeChanged = await pause();
    assert.equal(calls(), before);
    // Keep a valid assignment, but remove one of its two approved originals.
    const remaining = db
      .prepare(
        "SELECT sha256 FROM research_source WHERE tenant='local' AND actor='buyer_conveyancer' AND case_id='CASE-01' AND revision=1 AND name='title-register'",
      )
      .get();
    assert.ok(remaining);
    assert.equal(
      db
        .prepare(
          "DELETE FROM research_source WHERE tenant='local' AND actor='buyer_conveyancer' AND case_id='CASE-01' AND revision=1 AND name='property-form'",
        )
        .run().changes,
      1,
    );
    const changed = await resumeChanged();
    assert.equal(changed.status, "completed");
    assert.equal(JSON.parse(changed.output_json).citation, "title-register");
    const receipts = state
      .prepare(
        "SELECT receipt FROM effects WHERE execution=? AND target='collection' AND state='receipt'",
      )
      .all(changed.execution);
    assert.equal(receipts.length, 1);
    const bytes = JSON.parse(receipts[0].receipt).completed;
    assert.equal(
      JSON.parse(Buffer.from(bytes).toString()).citation.id,
      remaining.sha256,
    );
    console.log("Resumed review used only the remaining authorized original");

    const afterChange = calls();
    const resumeRevoked = await pause();
    assert.equal(
      db
        .prepare(
          "DELETE FROM research_grant WHERE tenant='local' AND actor='buyer_conveyancer' AND case_id='CASE-01' AND revision=1",
        )
        .run().changes,
      1,
    );
    const revoked = await resumeRevoked();
    assert.equal(revoked.status, "failed");
    assert.ok(!revoked.output_json);
    assert.equal((await read(actor, "research", input)).status, "failed");
    assert.equal(
      JSON.parse((await read(actor, "research_access", key)).output_json)
        .research_task,
      "",
    );
    assert.equal(calls(), afterChange);
    console.log("Revoked grant denied on resume and fresh invocation");
  } finally {
    db.close();
  }
}
state.close();
console.log(
  "Private routes, seller, stale revision and wrong case denied before retrieval",
);
