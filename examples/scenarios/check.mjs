// Qualify the same declarative runner against two real authenticated applications.
import assert from "node:assert/strict";
import { once } from "node:events";
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { open } from "node:fs/promises";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import {
  FastgenticClient,
  ScenarioSession,
} from "../../sdk/packages/client/dist/index.js";
import { buildExplorer } from "../explorer/build.mjs";
import { prepareInspectionFixture } from "../explorer/fixture.mjs";
import { write, sha } from "../travel/runtime.mjs";
const root = resolve(process.argv[2]);
mkdirSync(root, { mode: 0o700 });
await buildExplorer(join(root,"web"));
for (const app of ["invoice", "network"]) {
  const { work } = await prepareInspectionFixture(join(root, app), app);
  const manifest = JSON.parse(
    readFileSync(new URL(app + ".json", import.meta.url), "utf8"),
  );
  write(join(work, "profile.json"), {
    actor: "worker",
    workspace_deployment: "deployment.json",
    public: {
      [app + "." + (app === "invoice" ? "validate" : "topology")]: [
        app === "invoice" ? "validate" : "topology",
        app + "." + (app === "invoice" ? "validate" : "topology") + "@1",
      ],
    },
    components: ["ExecutionDetail@1"],
  });
  const tokenFile = join(work, "operator.token");
  const server = spawn(
    "fastgentic",
    [
      "sdk",
      "serve",
      work,
      "--port",
      "0",
      "--web-assets",
      join(root, "web"),
      "--token-file",
      tokenFile,
    ],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const end = once(server, "exit");
  let journal;
  try {
    const url = await Promise.race([
      once(server.stdout, "data", { signal: AbortSignal.timeout(30000) }).then(
        ([v]) => v.toString().trim(),
      ),
      end.then(() => {
        throw Error("Scenario gateway failed");
      }),
    ]);
    const client = new FastgenticClient({
      endpoint: url,
      allowLocalHttp: true,
      getAccessToken: async () => readFileSync(tokenFile, "utf8"),
    });
    const count = () => {
      const db = new DatabaseSync(join(work, "state/executions.sqlite"), {
        readOnly: true,
      });
      try {
        return db.prepare("SELECT COUNT(*) n FROM executions").get().n;
      } finally {
        db.close();
      }
    };
    const before = count();
    journal = await open(join(work, "scenario-audit.jsonl"), "wx", 0o600);
    await journal.writeFile(
      JSON.stringify({
        schema_version: 1,
        manifest_sha256: sha(JSON.stringify(manifest)),
        source: "synthetic-participant",
      }) + "\n",
    );
    await journal.sync();
    const records = [];
    const session = new ScenarioSession(
      manifest,
      new Map([["worker", client]]),
      async (event) => {
        records.push(event);
        await journal.write(JSON.stringify(event) + "\n");
        await journal.sync();
      },
    );
    session.resume();
    await session.autoplay();
    assert.equal(session.replay().receipts.length, 1);
    await session.act("confirm");
    assert.equal(session.replay().receipts.length, 2);
    const replay = session.replay();
    assert.equal(replay.source, "recorded-replay");
    assert.equal(count() - before, 2);
    assert.ok(records.every((r) => r.source === "synthetic-participant"));
    assert.deepEqual(
      records.map((r) => r.phase),
      ["intent", "receipt", "intent", "receipt"],
    );
    console.log(
      JSON.stringify({
        application: app,
        scenario: manifest.id,
        synthetic_actions: 2,
        real_authenticated_executions: 2,
        replay_invocations: 0,
        audit_records: records.length,
        result: "passed",
      }),
    );
  } finally {
    await journal?.close();
    if (server.exitCode === null && server.signalCode === null) {
      server.kill("SIGINT");
      const timer = setTimeout(() => server.kill("SIGKILL"), 5000);
      try {
        await end;
      } finally {
        clearTimeout(timer);
      }
    }
  }
}
