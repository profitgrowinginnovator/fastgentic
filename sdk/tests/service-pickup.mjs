import { verifyExecutedPassage } from "./house-auto-delivery.mjs";
import { checkEntry } from "./house-warmup.mjs";
// Installed synthetic fixture. Only the controller and two submitters log in.
// No browser, conveyancer session or worker credential is used by this client.
import { FastgenticClient } from "../packages/client/dist/index.js";
import { join } from "node:path";
import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";

const root = process.argv[2];
const { ports, assets } = JSON.parse(
  readFileSync(join(root, "website-launch.json"), "utf8"),
);
assert.ok(Number.isInteger(ports.website));
const endpoint = "http://127.0.0.1:" + ports.website;
const signal = AbortSignal.timeout(480000);
const phase = process.env.FASTGENTIC_ACTIVATION_STAGE;
assert.ok(["pause", "resume"].includes(phase));
const checkpoint = join(root, "pickup.json");
async function token(actor) {
  const invite = readFileSync(
    join(root, "credentials/website", actor),
    "utf8",
  ).trim();
  const res = await fetch(endpoint + "/local-access-token", {
    method: "POST",
    signal,
    redirect: "error",
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + invite,
    },
    body: "{}",
  });
  assert.equal(res.status, 200);
  const { access_token } = await res.json();
  return access_token;
}
async function connect(actor) {
  const access_token = await token(actor);
  return new FastgenticClient({
    endpoint,
    allowLocalHttp: true,
    getAccessToken: async () => access_token,
  });
}
async function control(label) {
  const client = await connect("estate_agent");
  try {
    const page = await client.workScreen(
      ["@authorized"],
      { history: false, task: null, page: 0 },
      undefined,
      signal,
    );
    assert.equal(page.spec.elements.card.props.title, "18 Willow Avenue");
    assert.deepEqual(
      page.actions.map((a) => a.label),
      [label],
    );
    await client.workScreen(
      ["@authorized"],
      page.page,
      { reference: page.actions[0].reference },
      signal,
    );
  } finally {
    await client.logout(signal);
  }
}
async function submit(actor, requestId, file) {
  const client = await connect(actor);
  try {
    await client.submitArtifact(
      { caseId: "CASE-01", requestId },
      new Blob([readFileSync(join(assets, "samples", file))]),
      signal,
    );
  } finally {
    await client.logout(signal);
  }
}
const query = (file, sql) => {
  const db = new DatabaseSync(join(root, "workspace/project", file), {
    readOnly: true,
  });
  try {
    return db.prepare(sql).all();
  } finally {
    db.close();
  }
};
const decisions = () =>
  JSON.stringify(
    query(
      "sql/business.sqlite",
      "SELECT * FROM matter_document_review_current ORDER BY case_id,actor,document_id,revision",
    ),
  );
async function check(buyer, seller, prior = []) {
  for (;;) {
    signal.throwIfAborted();
    try {
      const jobs = query(
        "state/executions.sqlite",
        `SELECT id,status,record,json_extract(record,'$.actor') actor,json_extract(record,'$.route') route FROM executions WHERE json_extract(record,'$.route') IN ('buyer_intake','seller_intake') ORDER BY actor,id`,
      );
      const findings = query(
        "workforce/workforce.db",
        "SELECT actor,request_id,digest,reply,json_extract(reply,'$.execution') id FROM review_receipt WHERE request_id LIKE 'finding:%' ORDER BY actor,id",
      );
      assert.ok(
        jobs.length <= buyer + seller && findings.length <= buyer + seller,
      );
      assert.ok(!jobs.some((j) => /failed|cancelled/i.test(j.status)));
      if (jobs.length === buyer + seller && findings.length === jobs.length) {
        assert.deepEqual(
          jobs.map((j) => [j.actor, j.route, j.status]),
          [...Array(buyer).fill("buyer"), ...Array(seller).fill("seller")].map(
            (s) => [s + "_service", s + "_intake", "Completed"],
          ),
        );
        assert.deepEqual(
          jobs.map((j) => [j.actor, j.id]),
          findings.map((j) => [j.actor, j.id]),
        );
        const project = join(root, "workspace/project");
        const groups = JSON.parse(readFileSync(join(project, "profile.json")))
          .continuations.activated;
        for (const [index, job] of jobs.entries()) {
          const group = groups.find((g) => g.runner === job.actor);
          if (!group?.starts.some((s) => s.evidence.passage)) continue;
          const record = JSON.parse(job.record);
          const matches = group.starts.filter(
            ({ key, evidence }) =>
              createHash("sha256")
                .update(
                  JSON.stringify([
                    record.tenant,
                    job.actor,
                    evidence.reader,
                    key,
                  ]),
                )
                .digest("hex") === findings[index].digest,
          );
          assert.equal(matches.length, 1);
          assert.ok(matches[0].evidence.passage);
          verifyExecutedPassage(
            project,
            matches[0],
            job.actor.split("_")[0],
            record,
          );
        }
        const fingerprints = jobs.map((job, index) =>
          createHash("sha256")
            .update(JSON.stringify([job, findings[index]]))
            .digest("hex"),
        );
        assert.ok(
          prior.every((pin) => fingerprints.includes(pin)),
          "a completed execution or its finding changed",
        );
        console.log("Verified service findings", buyer, seller);
        return fingerprints;
      }
    } catch (error) {
      if (![5, 776].includes(error.errcode)) throw error;
    }
    await delay(400, undefined, { signal });
  }
}
await checkEntry(
  endpoint,
  readFileSync(join(root, "credentials/website/buyer"), "utf8").trim(),
);
const before = decisions();
const revoke = process.env.FASTGENTIC_TEST_REVOKE === "1";
async function revokeWorker(worker, expected) {
  const res = await fetch(endpoint + "/workforce/review", {
    method: "POST",
    signal,
    redirect: "error",
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + (await token("estate_agent")),
    },
    body: JSON.stringify({
      work: "directory_change",
      change: {
        op: "revoke",
        subject: "18 Willow Avenue",
        worker,
      },
    }),
  });
  assert.equal(res.status, expected);
  await res.json();
}
function checkClearance(expected = ["seller_service"]) {
  const rows = query(
    "workforce/workforce.db",
    "SELECT actor FROM clearance WHERE tenant='local' AND case_id='18 Willow Avenue' AND actor IN ('buyer_service','seller_service') ORDER BY actor",
  );
  assert.deepEqual(
    rows.map((r) => r.actor),
    expected,
  );
}
if (phase === "pause") {
  await check(0, 0);
  await control("Start automation");
  const prior = await check(2, 2);
  if (revoke) {
    const both = ["buyer_service", "seller_service"];
    checkClearance(both);
    await revokeWorker("seller_service", 422);
    checkClearance(both);
    await revokeWorker("buyer_service", 200);
    checkClearance();
  } else await control("Pause automation");
  await submit("buyer", "Contribution-statement", "Buyer-contribution.pmd");
  await delay(1200);
  await check(2, 2, prior);
  writeFileSync(checkpoint, JSON.stringify({ prior, before }), {
    flag: "wx",
    mode: 0o600,
  });
} else {
  const saved = JSON.parse(readFileSync(checkpoint, "utf8"));
  assert.ok(saved.before === before);
  await check(2, 2, saved.prior);
  if (revoke) checkClearance();
  else await control("Resume automation");
  const queued = revoke ? saved.prior : await check(3, 2, saved.prior);
  await submit("seller", "Fixtures-confirmation", "Seller-fixtures.pmd");
  const complete = await check(revoke ? 2 : 3, 3, queued);
  if (revoke) {
    checkClearance();
    await delay(2000);
  } else await control("Pause automation");
  await check(revoke ? 2 : 3, 3, complete);
}
assert.ok(decisions() === before);
console.log("No human decision made by services", phase);

// The native harness compares every intake to the selected signed worker.
const pins = query(
  "state/executions.sqlite",
  "SELECT json_extract(record,'$.actor') actor, id, json_extract(record,'$.application_digest') digest FROM executions WHERE json_extract(record,'$.route') IN ('buyer_intake','seller_intake') ORDER BY actor,id",
).map(({ actor, id, digest }) => [actor, id, digest]);
assert.equal(pins.length, phase === "pause" ? 4 : revoke ? 5 : 6);
const pinFile = join(root, "browser-checkpoint.json");
if (phase === "resume") {
  const prior = JSON.parse(readFileSync(pinFile, "utf8"));
  assert.deepEqual(
    pins.filter(([, id]) => prior.some(([, old]) => old === id)),
    prior,
  );
}
writeFileSync(pinFile, JSON.stringify(pins), {
  flag: phase === "pause" ? "wx" : "w",
  mode: 0o600,
});

// Hold one live, paused gateway across the other installation's entire
// signed upgrade and rollback. The second assisted installation skips the
// rendezvous. Use an empty, private directory per test.
const overlap = process.env.FASTGENTIC_TEST_OVERLAP;
if (overlap && !revoke && phase === "pause") {
  let first = false;
  try {
    writeFileSync(join(overlap, "ready"), "paused", {
      flag: "wx",
      mode: 0o600,
    });
    first = true;
  } catch (error) {
    if (error.code !== "EEXIST") throw error;
    assert.equal(readFileSync(join(overlap, "completed"), "utf8"), "");
  }
  if (first) {
    for (;;) {
      try {
        assert.equal(readFileSync(join(overlap, "completed"), "utf8"), "");
        break;
      } catch (error) {
        if (error.code !== "ENOENT") throw error;
      }
      await delay(500, undefined, { signal });
    }
    await checkEntry(
      endpoint,
      readFileSync(join(root, "credentials/website/buyer"), "utf8").trim(),
    );
    await check(2, 2, JSON.parse(readFileSync(checkpoint, "utf8")).prior);
    assert.equal(decisions(), before);
    console.log(
      "Live assisted gateway retained paused work across manual rollback",
    );
  }
}
