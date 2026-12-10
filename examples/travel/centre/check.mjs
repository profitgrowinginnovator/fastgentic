// Exercise a running centre through the same API as the browser.
import assert from "node:assert/strict";
const origin = "http://127.0.0.1:49316";
async function post(path, input) {
  const response = await fetch(origin + path, {
    method: "POST",
    headers: { origin, "content-type": "application/json" },
    body: JSON.stringify(input),
    signal: AbortSignal.timeout(420000),
  });
  return { status: response.status, data: await response.json() };
}
const opened = await post("/api/open", {
  message: "I need to leave after 17:00.",
});
assert.equal(
  opened.data.execution?.subscription,
  "traveller_decision",
  JSON.stringify(opened),
);
const respond = (s, role, choice) =>
  post("/api/respond", {
    task: s.task,
    revision: s.execution.revision,
    subscription: s.execution.subscription,
    role,
    choice,
  });
const manager = await respond(opened.data, "traveller", "flight-1930");
assert.equal(manager.data.execution?.subscription, "manager_decision");
assert.equal((await respond(manager.data, "traveller", "approve")).status, 409);
const booked = await respond(manager.data, "manager", "approve");
assert.equal(booked.data.execution?.status, "completed");
assert.equal(booked.data.task, opened.data.task);
console.log(
  "Verified traveller selection, manager authorization and signed completion",
);
