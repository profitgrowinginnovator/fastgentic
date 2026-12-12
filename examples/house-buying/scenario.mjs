// Trusted local presenter entrypoint. No command, PID or arbitrary capability can be supplied.
import { resolve, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  mkdirSync,
  readFileSync,
  writeFileSync,
  appendFileSync,
} from "node:fs";
import { spawn } from "node:child_process";
import { once } from "node:events";
const catalogue = JSON.parse(
  readFileSync(new URL("./scenarios.json", import.meta.url)),
);
const [id, directory, ...extra] = process.argv.slice(2);
const scenario = catalogue.scenarios.find((item) => item.id === id);
if (!scenario || !directory || extra.length)
  throw Error(
    "Usage: node examples/house-buying/scenario.mjs " +
      catalogue.scenarios.map((s) => s.id).join("|") +
      " NEW_DIRECTORY",
  );
const root = resolve(directory),
  repo = fileURLToPath(new URL("../../", import.meta.url));
mkdirSync(root, { mode: 0o700 });
const journal = join(root, "scenario-audit.jsonl");
writeFileSync(
  join(root, "scenario.json"),
  JSON.stringify(
    {
      schema_version: 1,
      seed: "local-1",
      source: catalogue.source,
      reset_scope: catalogue.reset_scope,
      ...scenario,
    },
    null,
    2,
  ),
  { flag: "wx", mode: 0o600 },
);
const audit = (phase) =>
  appendFileSync(
    journal,
    JSON.stringify({
      scenario: id,
      source: "synthetic-participants",
      phase,
      timestamp: new Date().toISOString(),
    }) + "\n",
    { mode: 0o600, flush: true },
  );
audit("intent");
const child = spawn(
  process.execPath,
  [
    join(repo, scenario.script),
    ...scenario.args.map((arg) =>
      arg.replace("$session", join(root, "fixture")),
    ),
  ],
  { stdio: "inherit", timeout: scenario.budget_ms },
);
const stop = () => child.kill("SIGINT");
for (const signal of ["SIGINT", "SIGTERM"]) process.once(signal, stop);
try {
  const [code, signal] = await once(child, "exit");
  audit(code === 0 ? "verified" : "stopped-requires-inspection");
  console.log(
    JSON.stringify({ scenario: id, exit: code, signal, synthetic: true }),
  );
  if (code !== 0) process.exitCode = 1;
} finally {
  for (const signal of ["SIGINT", "SIGTERM"])
    process.removeListener(signal, stop);
}
