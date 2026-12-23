// Exercise the generated server entry without opening a listener or a case.
// The visitor creates its instructions directory before reading the web app.
// Withhold that app so startup must stop at the first missing asset.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

export function checkVisitorEntry(bundle) {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "visitor-entry-")));
  try {
    const entry = join(dir, "serve.mjs");
    copyFileSync(bundle, entry);
    const result = spawnSync(process.execPath, [entry], {
      cwd: dir,
      env: { HOME: dir, TMPDIR: dir },
      encoding: "utf8",
      timeout: 10000,
    });
    if (result.error) throw result.error;
    assert.equal(result.status, 1);
    assert.match(result.stderr, /ENOENT: .*web[/\\]app\.js/);
    assert(existsSync(join(dir, "instructions")), "Visitor entry did not run");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
