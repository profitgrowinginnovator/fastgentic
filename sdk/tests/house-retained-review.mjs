// Independent SDK client for two concurrently installed synthetic sales.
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
const checkpoint = "browser-checkpoint.json";
const prior = start ? [] : JSON.parse(read(checkpoint));
const reviews = [
  ["buyer_conveyancer", "lender"],
  ["seller_conveyancer", "fixtures"],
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
for (const [index, [actor, document_id]] of reviews.entries()) {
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
        capability: "review",
        input: { case_id: "CASE-01", document_id, revision: 1 },
      }),
    );
    assert.equal(result.status, "waiting");
    id = result.execution;
  } else id = prior[index][1];
  const view = await client.presentation(id);
  assert.deepEqual(
    view.actions.map((a) => a.label),
    ["Record document review"],
  );
  assert.match(view.applicationDigest, /^[0-9a-f]{64}$/);
  const other = read("credentials/website/" + reviews[1 - index][0]);
  await verifyPrivateOffer(endpoint, invitation, other, id);
  if (!start) await verifyJournalRevocation(endpoint, invitation, other, id);
  if (start) prior.push([actor, id, view.applicationDigest]);
  else {
    assert.equal(view.applicationDigest, prior[index][2]);
    // A synthetic race between two independently authorised requests.
    // Never retry if the result of either submission is unknown.
    const claim = () =>
      client.performPresentationAction(id, view.actions[0].reference);
    const attempts = await Promise.allSettled([claim(), claim()]);
    const winners = attempts.filter((result) => result.status === "fulfilled");
    const rejected = attempts.filter((result) => result.status === "rejected");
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
    console.log(
      "Rejected opposite firm, concurrent loser and stale approval",
      actor,
    );
  }
}
assert.notEqual(prior[0][1], prior[1][1]);
if (start)
  writeFileSync(join(session, checkpoint), JSON.stringify(prior), {
    flag: "wx",
    mode: 0o600,
  });
console.log("Two assigned document reviews", start ? "waiting" : "completed");
