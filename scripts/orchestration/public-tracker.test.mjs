import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { registeredIssues, tracker } from "./public-tracker.mjs";

const path = "/repos/profitgrowinginnovator/fastgentic/issues";
const issue = (number, state = "open") => ({
  number, state, title: "Tracked issue", labels: [{ name: "fastgentic-redesign" }],
});

test("a registry binds every RD issue to one exact public repository URL", () => {
  const backlog = JSON.parse(readFileSync(new URL("../../docs/orchestration/backlog.seed.json", import.meta.url)));
  assert.equal(registeredIssues(backlog).size, 17);
  backlog.tasks[1].github_issue = backlog.tasks[0].github_issue;
  assert.throws(() => registeredIssues(backlog), /Ambiguous/);
});

test("only the registered list and detail GETs share a bounded public snapshot", async () => {
  let calls = 0;
  let time = 0;
  const route = tracker(new Set([44, 45]), () => {
    calls += 1;
    return [issue(43), issue(44), issue(45, "closed"), { ...issue(46), pull_request: {} }];
  }, () => time);
  assert.equal((await route("PATCH", path + "/44"))[0], 405);
  assert.equal((await route("GET", path + "/43"))[0], 404);
  assert.equal((await route("GET", "//example.invalid" + path))[0], 404);
  assert.equal(calls, 0);
  const [open, closed, detail] = await Promise.all([
    route("GET", path + "?state=open"),
    route("GET", path + "?state=closed&page=1&per_page=1"),
    route("GET", path + "/44"),
  ]);
  assert.deepEqual(open, [200, [issue(44)]]);
  assert.deepEqual(closed, [200, [issue(45, "closed")]]);
  assert.deepEqual(detail, [200, issue(44)]);
  assert.equal(calls, 1);
  time = 120000;
  await route("GET", path);
  assert.equal(calls, 2);
});

test("a refresh failure never serves the previous issue state or retries immediately", async () => {
  let calls = 0;
  let time = 0;
  const route = tracker(new Set([44, 45]), () => {
    calls += 1;
    return calls === 1 ? [issue(44), issue(45)] : [issue(44)];
  }, () => time);
  assert.equal((await route("GET", path + "/44"))[0], 200);
  time = 120000;
  assert.equal((await route("GET", path + "/44"))[0], 503);
  assert.equal((await route("GET", path))[0], 503);
  assert.equal(calls, 2);
});
