// Run from the checkout with the signed example assets and Chromium installed.
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { currentBuyerProposal } from "../house-buying/portal/proposal-delivery.mjs";

const [source, execution, output, ...extra] = process.argv.slice(2);
if (!source || !execution || !output || extra.length)
  throw Error(
    "Supply BUYER_FUNDING_WORKSPACE PROPOSAL_EXECUTION NEW_PRIVATE_DIRECTORY",
  );
const buyerSource = resolve(source);
currentBuyerProposal(buyerSource, execution);
process.umask(0o077);
const root = resolve(output);
mkdirSync(root, { mode: 0o700 });
writeFileSync(join(root, ".gitignore"), "*\n", { flag: "wx" });
const examples = fileURLToPath(new URL("../", import.meta.url));
const estate = join(root, "estate"),
  buyer = join(root, "buyer"),
  seller = join(root, "seller");
function run(script, ...args) {
  const result = spawnSync(
    process.execPath,
    [join(examples, script), ...args],
    {
      cwd: join(examples, ".."),
      stdio: "inherit",
      timeout: 10 * 60_000,
    },
  );
  if (result.error) throw result.error;
  if (result.status !== 0)
    throw Error(
      `${script} failed (${result.signal ?? result.status}). Private evidence remains under ${root}`,
    );
}
for (const [profile, workspace] of [
  ["portfolio", estate],
  ["funding", buyer],
  ["seller", seller],
]) {
  run(
    `conveyancing/portal/${profile}-prepare.mjs`,
    workspace,
    "--federated-inbox",
  );
  run("conveyancing/portal/build.mjs", join(workspace, "web"));
}
run("federation/estate-proposal-check.mjs", buyerSource, execution, estate);
run("federation/estate-circulation-check.mjs", estate);
run("federation/human-price-check.mjs", estate, buyer, seller);
run("federation/human-date-check.mjs", estate, buyer, seller);
console.log(
  "Three signed firms agreed the price and day. Private workspaces and screenshots:",
  root,
);
