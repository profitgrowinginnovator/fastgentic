// Exercise the CLI guard without starting a visitor or creating a sale.
import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

for (const [flags, message] of [
  [["--tour", "--headless", "--exit-after-autoplay"], /Usage: node/],
  [[], /legacy portal is retired/],
  [["--autoplay"], /legacy portal is retired/],
  [["--resume"], /no completed showcase preparation/],
]) {
  test(
    "historical launcher rejects " + (flags.join(" ") || "new sessions"),
    () => {
      const root = mkdtempSync(join(tmpdir(), "fg-legacy-"));
      const target = join(root, "unowned");
      try {
        const result = spawnSync(
          process.execPath,
          ["examples/house-buying/start.mjs", target, ...flags],
          {
            cwd: new URL("../../", import.meta.url),
            timeout: 15000,
            encoding: "utf8",
          },
        );
        assert.equal(result.status, 1);
        assert.match(result.stderr, message);
        assert.equal(existsSync(target), false);
      } finally {
        rmdirSync(root);
      }
    },
  );
}
