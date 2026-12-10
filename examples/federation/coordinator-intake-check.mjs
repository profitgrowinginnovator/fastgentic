// Qualify an intake with a durable link to the buyer's original proposal execution.
import assert from "node:assert/strict";
import { appendFileSync, cpSync, mkdirSync, mkdtempSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { prepare } from "../conveyancing/coordinator/session.mjs";
import { pair } from "../conveyancing/portal/proposal-delivery.mjs";
import { recordInstaller } from "../conveyancing/portal/record-installer.mjs";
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
  new URL("../conveyancing/coordinator/", import.meta.url),
);
for (const file of [
  "schema.sql",
  "records.json",
  "application.json",
  "statements",
])
  cpSync(join(source, file), join(stage, file), { recursive: true });
const records = read(join(stage, "records.json"));
appendFileSync(
  join(stage, "schema.sql"),
  `
CREATE TABLE peer_offer_source(case_id TEXT NOT NULL,revision INTEGER NOT NULL,price_pence INTEGER NOT NULL,proposal_id TEXT NOT NULL UNIQUE CHECK(length(proposal_id) BETWEEN 1 AND 128),PRIMARY KEY(case_id,revision)) STRICT;
CREATE TRIGGER apply_peer_offer AFTER INSERT ON peer_offer_source BEGIN
 INSERT INTO offer(case_id,revision,price_pence,status) VALUES(NEW.case_id,NEW.revision,NEW.price_pence,'proposed');
END;
`,
);
const fields = {
  case_id: "text",
  revision: "integer",
  price_pence: "integer",
  proposal_id: "text",
};
const route = "receive_linked_proposal",
  names = Object.keys(fields);
recordInstaller(
  stage,
  records,
  "peer_offer_source",
  "proposal_id",
  fields,
)(route, names, names, [
  [
    "write",
    `INSERT INTO peer_offer_source SELECT ?1,?2,?3,?4 FROM active_deal d WHERE d.case_id=?1 AND d.revision=?2-1 AND ?3 BETWEEN 1 AND 100000000000 AND ?3<>d.price_pence AND NOT EXISTS(SELECT 1 FROM completion_event e WHERE e.case_id=?1 AND e.event IN ('withdrawn','exchanged')) AND NOT EXISTS(SELECT 1 FROM offer o WHERE o.case_id=?1 AND o.revision>=?2) ON CONFLICT DO NOTHING`,
  ],
  [
    "read",
    "SELECT * FROM peer_offer_source WHERE case_id=?1 AND revision=?2 AND price_pence=?3 AND proposal_id=?4",
  ],
]);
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
