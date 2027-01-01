import plans from "./house-record-plan.cjs";
// Synthetic upstream alert inserted while an authenticated exchange task waits.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { FastgenticClient } from "../packages/client/dist/index.js";
const root = process.argv[2];
const project = join(root, "project");
const endpoint = readFileSync(join(root, "url"), "utf8").trim();
assert.equal(new URL(endpoint).hostname, "127.0.0.1");
const tokens = JSON.parse(readFileSync(join(project, "test-invitations.json")));
const db = new DatabaseSync(join(project, "sql/business.sqlite"));
const hash = (s) => createHash("sha256").update(s).digest("hex");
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
const app = "matter_portfolio",
  cid = "CASE-02";
const actor = client("coordinator");
async function advance(state) {
  for (let step = 0; step < 8 && state.status === "runnable"; step++)
    state = await actor.resume(state.execution, undefined, state.revision);
  return state;
}
try {
  assert.equal(
    db
      .prepare(
        "SELECT evidence FROM matter_decision WHERE case_id='CASE-01' AND event='registered'",
      )
      .get()?.evidence,
    hash("synthetic:revision2:registered"),
  );
  const evidence = hash("synthetic:second:exchange");
  if (process.argv[3] === "prepared") {
    assert.equal(
      db
        .prepare(
          "SELECT evidence FROM matter_ready WHERE actor='coordinator' AND case_id=? AND event='exchanged'",
        )
        .get(cid)?.evidence,
      evidence,
    );
  } else {
    assert.equal(
      db
        .prepare(
          "SELECT count(*) AS n FROM matter_assignment WHERE case_id=? AND actor='coordinator'",
        )
        .get(cid).n,
      0,
    );
    db.exec("PRAGMA foreign_keys=ON; BEGIN");
    db.prepare(
      "INSERT INTO matter_assignment(tenant,actor,case_id) VALUES('local','coordinator',?)",
    ).run(cid);
    for (const table of [
      "participant",
      "settlement",
      "completion_calendar",
      "shared_fact",
    ]) {
      const columns = db
        .prepare("PRAGMA table_info(" + table + ")")
        .all()
        .map((c) => c.name)
        .filter((n) => n !== "case_id")
        .join(",");
      db.prepare(
        "INSERT INTO " +
          table +
          " (case_id," +
          columns +
          ") SELECT ?," +
          columns +
          " FROM " +
          table +
          " WHERE case_id='CASE-01'" +
          (table === "participant" ? "" : " AND revision=1"),
      ).run(cid);
    }

    db.prepare(
      "INSERT INTO matter_mandate VALUES('local','coordinator',?,1,'exchanged',?)",
    ).run(cid, evidence);
    db.exec("COMMIT");
  }
  const input = { case_id: cid, revision: 1, evidence };
  const state = await advance(
    await actor.invoke({ application: app, capability: "exchange", input }),
  );
  assert.equal(state.status, "waiting");
  const reference = (await actor.presentation(state.execution)).actions[0]
    .reference;
  await assert.rejects(
    client("estate_agent").performPresentationAction(
      state.execution,
      reference,
    ),
  );
  const hold = plans.lookup(new URL("../../examples/house-buying/",import.meta.url),"coordinator/statements/report_fraud_set");
  assert.equal(
    db.prepare(hold).run(cid, 1, hash("synthetic:alert")).changes,
    1,
  );
  const result = await advance(
    await actor.performPresentationAction(state.execution, reference),
  );
  console.log("Decision after new alert", result.status, result.failure);
  assert.equal(result.status, "failed");
  await assert.rejects(
    actor.performPresentationAction(state.execution, reference),
  );
  for (const table of ["completion_event", "matter_decision"])
    assert.equal(
      db
        .prepare("SELECT count(*) AS n FROM " + table + " WHERE case_id=?")
        .get(cid).n,
      0,
    );
  const detail = await actor.invoke({
    application: app,
    capability: "detail",
    input: { case_id: cid },
  });
  const fields = JSON.parse(detail.output_json);
  assert.equal(fields.exchange_task, "");
  assert.match(fields.next_step, /on hold/);
  console.log(
    "Blocked stale exchange, wrong principal and replay. No sale event or decision was written.",
  );
} finally {
  db.close();
}
