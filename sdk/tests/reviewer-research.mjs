import assert from "node:assert/strict";
import { FastgenticClient } from "@fastgentic/client";
const sessions = JSON.parse(process.env.FG_SESSIONS);
const as = (actor) =>
  new FastgenticClient({
    endpoint: process.env.FG_URL,
    allowLocalHttp: true,
    getAccessToken: async () => sessions[actor],
  });
const original = process.env.FG_ORIGINAL;
const owner = as("engine"),
  reviewer = as("reviewer");
const review = await owner.invoke({
  application: "conveyancing",
  capability: "review",
  input: { case_id: "case", original, deadline: Date.now() + 3600000 },
});
assert.equal(review.status, "waiting");
assert.equal(review.subscription, "review-case");
const revision = await reviewer.claimTask(review.execution, 0);
const research = await reviewer.invoke({
  application: "conveyancing",
  capability: "research",
  input: { task: review.execution, case_id: "case", original, revision },
});
assert.notEqual(research.execution, review.execution);
assert.equal(research.status, "waiting");
assert.ok(research.subscription.startsWith("child:"));
await assert.rejects(owner.resume(research.execution), (e) => e.status === 422);
const child = await reviewer.resume(research.subscription.slice(6));
assert.equal(child.status, "completed");
const result = await reviewer.resume(research.execution);
assert.equal(result.status, "completed");
console.log(
  "SDK started a separately owned research execution, rejected case-owner resume, completed signed model work and resumed the reviewer's execution.",
);
