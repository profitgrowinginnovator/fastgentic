// Test-only local credential exchange. The sample receives an access token.
import { existsSync, readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { readWork } from "../../target/pr-14/work.mjs";
const [root, stage] = process.argv.slice(2);
assert.ok(["before", "after"].includes(stage));
const packaged = existsSync(root + "/website-launch.json");
const { ports } = JSON.parse(
  readFileSync(root + (packaged ? "/website-launch.json" : "/launch.json")),
);
const port = packaged ? ports.website : ports.desk;
const invitation =
  root +
  (packaged
    ? "/credentials/website/dani"
    : "/workspace/profile/invitations/dani");
assert.ok(Number.isInteger(port) && port > 1024 && port < 65536);
const endpoint = "http://127.0.0.1:" + port;
const signal = AbortSignal.timeout(15000);
const response = await fetch(endpoint + "/local-access-token", {
  method: "POST",
  redirect: "error",
  signal,
  body: "{}",
  headers: {
    "Content-Type": "application/json",
    Authorization: "Bearer " + readFileSync(invitation, "utf8").trim(),
  },
});
assert.equal(response.status, 200);
const { access_token } = await response.json();
const { workQueues } = JSON.parse(
  readFileSync("examples/shared-inbox/workspace.json"),
);
const history = stage === "after";
const page = await readWork({
  endpoint,
  getAccessToken: async () => access_token,
  queues: packaged ? ["@authorized"] : workQueues,
  history,
  signal,
});
assert.equal(page.history, history);
assert.equal(page.page, 0);
assert.equal(
  page.labels.filter(
    (label) => label === (history ? "View decision" : "Open & claim"),
  ).length,
  2,
);
console.log(
  history
    ? "Headless client saw both decisions."
    : "Headless client saw both claim offers.",
);
