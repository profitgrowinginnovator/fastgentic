// Qualification only. Exercise the extracted kit, never a source fixture.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { once } from "node:events";
import {
  copyFileSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { services } from "../../examples/services.mjs";
import { FastgenticClient } from "@fastgentic/client";

const [cli, kit] = process.argv.slice(2).map((p) => resolve(p));
const profile = JSON.parse(readFileSync(join(kit, "profile.json")));
const routes = profile.profiles.workspace.routes;
assert.equal(existsSync(join(kit, "seed/statements")), false);
assert.deepEqual(
  routes.sql.files.map((file) => file.guest_path),
  ["/data"],
);
const grants = routes.sql.manifest.max_grants;
assert.equal(grants.length, 2);
assert.ok(grants.includes("fs:sql"));
assert.match(
  grants.find((scope) => scope.startsWith("sql:")),
  /^sql:plan:[a-f0-9]{64}$/,
);
for (const config of Object.values(profile.profiles)) {
  for (const principal of Object.values(config.identities)) {
    for (const scope of principal.scopes.filter((s) => s.startsWith("sql:"))) {
      assert.ok(grants.includes(scope));
    }
  }
}
const work = mkdtempSync(join(tmpdir(), "embedded-records-"));
const state = join(work, "state");
const token = join(work, "token");
const expired = join(work, "expired");
const run = (name, args, env) =>
  execFileSync(
    process.execPath,
    [fileURLToPath(new URL(name, import.meta.url)), ...args],
    {
      cwd: work,
      encoding: "utf8",
      timeout: 240000,
      env: { ...process.env, ...env },
    },
  );
let bookmark;
try {
  for (const phase of ["start", "restore"]) {
    const owned = services();
    try {
      const server = await owned.launch(
        cli,
        [
          "sdk",
          "serve",
          kit,
          "--token-file",
          token,
          "--state-dir",
          state,
          "--port",
          "0",
        ],
        { cwd: work, stdio: ["ignore", "pipe", "inherit"] },
        "SIGINT",
      );
      const [data] = await once(server.stdout, "data", {
        signal: AbortSignal.timeout(90000),
      });
      const url = data.toString().trim();
      assert.match(url, /^http:\/\/127\.0\.0\.1:\d+$/);
      const auth = { FG_URL: url, FG_TOKEN_FILE: token };
      if (phase === "start") {
        const client = new FastgenticClient({
          endpoint: url,
          allowLocalHttp: true,
          getAccessToken: async () => readFileSync(token, "utf8").trim(),
        });
        const found = await client.invoke({
          application: "network",
          capability: "topology",
          input: { node: "edge-a" },
        });
        assert.equal(found.status, "completed");
        assert.deepEqual(JSON.parse(found.output_json), {
          node: "edge-a",
          link: "down",
          engineer: "field-tech",
        });
        const missing = await client.invoke({
          application: "network",
          capability: "topology",
          input: { node: "absent" },
        });
        assert.equal(missing.status, "failed");
        assert.equal(missing.failure, "conflict");
        assert.equal(missing.output_json, null);
        assert.equal(missing.subscription, null);
        console.log(
          "Direct signed topology lookup and terminal missing-key conflict passed",
        );
        console.log(
          run("delegation.mjs", [], {
            FASTGENTIC_ENDPOINT: url,
            FASTGENTIC_TOKEN_FILE: token,
          }),
        );
        const reply = execFileSync(
          process.execPath,
          [join(kit, "headless.mjs"), "edge-a"],
          {
            cwd: work,
            timeout: 180000,
            encoding: "utf8",
            env: {
              ...process.env,
              FASTGENTIC_ENDPOINT: url,
              FASTGENTIC_TOKEN_FILE: token,
            },
          },
        );
        assert.ok(reply.includes("edge-a") && reply.includes("field-tech"));
        console.log("Packaged headless adapter returned the scoped device");
        copyFileSync(token, expired);
        bookmark = run("restart.mjs", ["start"], auth);
      } else {
        run("restart.mjs", ["expired"], {
          ...auth,
          FG_TOKEN_FILE: expired,
          FG_BOOKMARK: bookmark,
        });
        console.log(
          run("restart.mjs", ["restore"], { ...auth, FG_BOOKMARK: bookmark }),
        );
      }
    } finally {
      await owned.close();
    }
    assert.equal(existsSync(token), false);
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
