// Staff and customer test actors operate against separate private deployments.
import { openSync, closeSync, mkdirSync, existsSync } from "node:fs";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
process.umask(0o077);
const [out, variant = "both"] = process.argv.slice(2);
if (!out || !["baseline", "revised", "both"].includes(variant))
  throw Error(
    "Usage: node examples/conveyancing/journey.mjs NEW_DIRECTORY [baseline|revised|both]",
  );
const dir = resolve(out),
  src = fileURLToPath(new URL("./", import.meta.url));
if (existsSync(dir))
  throw Error("Choose a new output directory for this qualification run.");
mkdirSync(dir, { mode: 0o700 });
async function exercise(name, file, ...args) {
  const path = join(dir, name + ".log"),
    log = openSync(path, "wx", 0o600);
  try {
    console.log("Running", name, "—", path);
    const child = spawn(process.execPath, [join(src, file), ...args], {
      stdio: ["ignore", log, log],
      timeout: 900000,
      killSignal: "SIGTERM",
    });
    const [status, signal] = await once(child, "exit");
    if (status !== 0)
      throw Error(name + " failed (" + (signal ?? status) + "). See " + path);
  } finally {
    closeSync(log);
  }
}
await exercise(
  "advisers",
  "knowledge/advice-check.mjs",
  join(dir, "advice.json"),
);
await exercise(
  "legal-review",
  "buyerlegal/check.mjs",
  join(dir, "review.json"),
  join(dir, "advice.json"),
);
await exercise(
  "seller-enquiries",
  "sellerfirm/check.mjs",
  join(dir, "seller.json"),
  join(dir, "review.json"),
);
for (const scenario of variant === "both" ? ["baseline", "revised"] : [variant])
  await exercise(scenario, "coordinator/settlement-check.mjs", dir, scenario);
console.log("Verified journey logs in", dir);
