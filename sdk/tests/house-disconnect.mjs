// Run against an otherwise idle factory workspace. Interrupt only a read
// after the execution provider has entered its journal transaction.
import assert from "node:assert/strict";
import { readFileSync, watch, existsSync } from "node:fs";
import { join } from "node:path";
import { checkEntry } from "./house-warmup.mjs";
const root = process.argv[2],
  workspace = join(root, "session/workspace");
const url = new URL(readFileSync(join(root, "url"), "utf8").trim());
assert.equal(url.hostname, "127.0.0.1");
const invitation = readFileSync(
  join(workspace, "invitations/buyer_conveyancer"),
  "utf8",
).trim();
const post = (path, token, signal) =>
  fetch(new URL(path, url), {
    method: "POST",
    redirect: "error",
    headers: {
      Authorization: "Bearer " + token,
      "Content-Type": "application/json",
    },
    body: "{}",
    signal,
  });
const auth = await post(
  "/local-access-token",
  invitation,
  AbortSignal.timeout(10000),
);
assert.equal(auth.status, 200);
const { access_token } = await auth.json();
const state = join(workspace, "project/state");
const controller = new AbortController();
const lock = join(state, "executions.sqlite.lock");
assert(!existsSync(lock));
const observer = watch(state, () => {
  if (existsSync(lock)) controller.abort();
});
try {
  await assert.rejects(
    post(
      "/invoke/matter_portfolio.entry",
      access_token,
      AbortSignal.any([controller.signal, AbortSignal.timeout(15000)]),
    ),
    { name: "AbortError" },
  );
  assert(controller.signal.aborted);
} finally {
  observer.close();
}
await checkEntry(url, invitation);
assert(!existsSync(lock));
