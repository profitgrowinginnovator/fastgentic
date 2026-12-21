import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { FastgenticClient, FastgenticError } from "../../../sdk/packages/client/dist/index.js";

const [workspace, endpoint] = process.argv.slice(2);
if (!workspace || !endpoint)
  throw new Error("Supply the signed workspace and loopback gateway URL");
const make = (token) =>
  new FastgenticClient({
    endpoint,
    allowLocalHttp: true,
    getAccessToken: async () => token,
  });
const owner = make(readFileSync(join(workspace, "token"), "utf8").trim());
// The token file precedes resident WASM initialization on a cold runner.
// Only discovery is safe to repeat. A timed-out invoke may already own a ticket.
const started = Date.now();
for (let attempt = 1; ; attempt++) {
  try {
    assert.deepEqual(await owner.discover(), ["service.incident"]);
    console.log("Signed catalogue ready after", Date.now() - started, "ms");
    break;
  } catch (error) {
    if (!(error instanceof FastgenticError) || error.status !== 503 || attempt >= 3)
      throw error;
    console.log("Gateway still loading, retrying discovery", attempt);
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
}
const invocation = {
  application: "service",
  capability: "incident",
  input: { ticket: "Native action qualification" },
};
const waiting = await owner.invoke(invocation);
assert.equal(waiting.status, "waiting");
const journal = owner.observeExecution(waiting.execution, {
  transport: "stream",
});
const { value: first } = await journal.next();
await journal.return();
assert.equal(first.snapshot.status, "waiting");
const action = first.presentation.actions.find(
  ({ id }) => id === "acknowledge",
);
assert.ok(action);

const credentials = JSON.parse(
  readFileSync(join(workspace, "credentials.json"), "utf8"),
);
for (const [actor, credential] of Object.entries(credentials)) {
  const login = await fetch(new URL("/local-access-token", endpoint), {
    method: "POST",
    headers: {
      Authorization: "Bearer " + credential,
      "Content-Type": "application/json",
    },
    body: "{}",
  });
  assert.equal(login.status, 200, actor);
  const other = make((await login.json()).access_token);
  await assert.rejects(
    other.performPresentationAction(waiting.execution, action.reference),
  );
  await assert.rejects(other.presentationActions(waiting.execution));
}

const accepted = await owner.performPresentationAction(
  waiting.execution,
  action.reference,
);
assert.equal(accepted.status, "runnable");
await assert.rejects(
  owner.performPresentationAction(waiting.execution, action.reference),
);
const completed = await owner.resume(
  waiting.execution,
  undefined,
  accepted.revision,
);
assert.equal(completed.status, "completed");
assert.equal(JSON.parse(completed.output_json).decision, "approve");
const reconnect = owner.observeExecution(waiting.execution, {
  after: first.cursor,
  transport: "stream",
});
try {
  let state;
  for await (const update of reconnect) {
    if (update.snapshot) state = update.snapshot;
  }
  assert.equal(state?.revision, completed.revision);
  assert.equal(state?.status, "completed");
} finally {
  await reconnect.return();
}

const cancelled = await owner.invoke(invocation);
assert.equal(cancelled.status, "waiting");
const cancellation = await owner.cancel(
  cancelled.execution,
  cancelled.revision,
);
assert.equal(cancellation.status, "cancelled");
console.log(
  "Signed handoff, reconnect, resume, cancellation, role denial, tenant denial and spent reference passed.",
);
