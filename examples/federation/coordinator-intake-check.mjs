import plans from "../../sdk/tests/house-record-plan.cjs";
// Qualify an intake with a durable link to the buyer's original proposal execution.
import assert from "node:assert/strict";
import { cpSync, mkdirSync, mkdtempSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { prepare } from "../house-buying/coordinator/session.mjs";
import { pair } from "../house-buying/portal/proposal-delivery.mjs";
import {
  linkedProposalRoute as route,
  installLinkedProposal,
} from "./linked-proposal.mjs";
import { read, write } from "../travel/runtime.mjs";
import { deliverLinkedProposal } from "./deliver-linked-proposal.mjs";
import { query } from "./price-delivery.mjs";
const [buyer, proposal, out] = process.argv.slice(2);
if (!out)
  throw Error(
    "Supply BUYER_FUNDING_WORKSPACE PROPOSAL_EXECUTION NEW_PRIVATE_DIRECTORY",
  );
process.umask(0o077);
const work = resolve(out),
  dir = join(work, "coordinator");
mkdirSync(work, { mode: 0o700 });
const stage = mkdtempSync(join(work, "profile-"));
const source = fileURLToPath(
  new URL("../house-buying/coordinator/", import.meta.url),
);
plans.stage(source,stage);
  for (const file of ["records.json","application.json"])
  cpSync(join(source, file), join(stage, file), { recursive: true });
const records = read(join(stage, "records.json"));
installLinkedProposal(stage, records);
write(join(stage, "records.json"), records);
await prepare(dir, {
  source: stage,
  configureIdentities(ids, caps) {
    ids.buyerfirm.scopes = ["invoke:" + route, ...caps[route].permissions];
  },
});
pair(resolve(buyer), dir);
const first = await deliverLinkedProposal(resolve(buyer), dir, proposal);
assert.deepEqual(
  await deliverLinkedProposal(resolve(buyer), dir, proposal),
  first,
);
assert.equal(
  query(
    join(dir, "sql/business.sqlite"),
    "SELECT count(*) n FROM peer_offer_source",
  ).n,
  1,
);
assert.equal(
  query(
    join(dir, "sql/business.sqlite"),
    "SELECT count(*) n FROM offer WHERE status='proposed'",
  ).n,
  1,
);
console.log(
  "Signed coordinator retained the original proposal execution and one proposed offer after duplicate delivery.",
  JSON.stringify(first),
);
