import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

test("workspace schedule visibility changes only JSON bindings", () => {
  const dir = mkdtempSync(join(tmpdir(), "schedule-bindings-"));
  const file = join(dir, "workspace.json");
  function compile(schedules) {
    const config = {
      name: "Dispatch",
      list: {
        application: "queue",
        capability: "list",
        key: "id",
        label: "title",
        status: "status",
      },
      detail: { application: "queue", capability: "get", input: "id" },
      schedules,
    };
    writeFileSync(file, JSON.stringify(config));
    execFileSync(process.execPath, ["embed/build-workspace.mjs", file, dir], {
      stdio: "pipe",
    });
    const html = readFileSync(join(dir, "index.html"), "utf8");
    const binding = html.match(
      /id="workspace-bindings" type="application\/json">([^<]+)</,
    );
    assert.equal(JSON.parse(binding[1]).schedules, schedules);
    return readFileSync(join(dir, "app.js"));
  }
  try {
    const original = compile(undefined);
    assert.deepEqual(compile(true), original);
    assert.throws(() => compile("false"), /Invalid schedule visibility/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
