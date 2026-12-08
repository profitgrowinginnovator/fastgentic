import { FastgenticClient } from "@fastgentic/client";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
const sessions = JSON.parse(process.env.FG_SESSIONS);
const versions = JSON.parse(process.env.FG_VERSIONS);
const client = (actor) =>
  new FastgenticClient({
    endpoint: process.env.FG_URL,
    allowLocalHttp: true,
    getAccessToken: async () => sessions[actor],
  });
const reviewer = client("reviewer");
assert.deepEqual(await reviewer.listTasks(), [{ task: "task", revision: 0 }]);
assert.deepEqual(await client("other").listTasks(), []);
await assert.rejects(
  client("other").claimTask("task", 0),
  (e) => e.status === 422,
);
const claims = await Promise.allSettled([
  reviewer.claimTask("task", 0),
  reviewer.claimTask("task", 0),
]);
assert.equal(
  claims.filter((c) => c.status === "fulfilled" && c.value === 1).length,
  1,
);
const proof = process.env.FG_DOCS;
const original = await readFile(proof + "/original.docx");
const edited = await readFile(proof + "/reviewed.docx");
await assert.rejects(
  client("other").downloadOriginal("task", 1, versions.original),
);
assert.deepEqual(
  Buffer.from(await reviewer.downloadOriginal("task", 1, versions.original)),
  original,
);
await assert.rejects(
  reviewer.importReviewedDocument("task", edited),
  (e) => e.status === 403,
);
await assert.rejects(
  client("editor").importReviewedDocument("task", original),
  (e) => e.status === 409,
);
assert.equal(
  await client("editor").importReviewedDocument("task", edited),
  versions.reviewed,
);
assert.equal(
  await reviewer.saveReviewDraft(
    "task",
    1,
    versions.original,
    "Synthetic term amended",
  ),
  2,
);
await assert.rejects(
  reviewer.submitReview("task", 0, versions.original, versions.reviewed),
  (e) => e.status === 422,
);
await assert.rejects(
  reviewer.submitReview("task", 2, versions.original, "0".repeat(64)),
  (e) => e.status === 422,
);
const submit = () =>
  reviewer.submitReview(
    "task",
    2,
    versions.original,
    versions.reviewed,
    undefined,
    "submission-42",
  );
assert.equal(await submit(), 3);
assert.equal(await submit(), 3);
await assert.rejects(
  reviewer.submitReview(
    "task",
    2,
    versions.original,
    "0".repeat(64),
    undefined,
    "submission-42",
  ),
  (e) => e.status === 422,
);
await assert.rejects(
  reviewer.submitReview("task", 2, versions.original, versions.reviewed),
  (e) => e.status === 422,
);
console.log(
  "Signed workforce SDK: unauthorised claim rejected; concurrent claims produced one winner; stale revision, unknown document and duplicate submission rejected.",
);
