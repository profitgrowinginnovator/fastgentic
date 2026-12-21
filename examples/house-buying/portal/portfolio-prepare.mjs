import {
  installMilestoneReceipt,
  milestonePeer,
} from "../../federation/milestone-receipt.mjs";
import {
  datePeers,
  installEstateDates,
} from "../../federation/date-consent.mjs";
import {
  addEstateConsent,
  decisionPeers,
} from "../../federation/estate-consent.mjs";
// The estate firm's private sales book contains only synthetic listing and progress data.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import {
  firmInbox,
  provisionConnection,
} from "../../federation/seller-inbox.mjs";
import {
  addOfferCoordination,
  addPeerProposal,
} from "./offer-coordination.mjs";
import { recordInstaller } from "./record-installer.mjs";
import { participants } from "./credentials.mjs";
import { deployFirm, host } from "../deploy.mjs";
import { write } from "../../travel/runtime.mjs";
process.umask(0o077);
if (!process.argv[2])
  throw Error("Supply a new private estate workspace directory");
const work = resolve(process.argv[2]);
mkdirSync(work, { mode: 0o700 });
const stage = mkdtempSync(join(work, "authoring-")),
  dir = join(work, "estatefirm");
try {
  writeFileSync(join(work, ".gitignore"), "*\n", { flag: "wx" });
  mkdirSync(join(stage, "statements"));
  writeFileSync(
    join(stage, "schema.sql"),
    `CREATE TABLE listing(case_id TEXT PRIMARY KEY CHECK(length(case_id) BETWEEN 1 AND 64),property TEXT NOT NULL CHECK(length(property) BETWEEN 1 AND 80),price INTEGER NOT NULL CHECK(price BETWEEN 1 AND 100000000000),stage TEXT NOT NULL CHECK(stage IN ('listed','offer_received','sale_agreed'))) STRICT; PRAGMA user_version=1;`,
  );
  const rec = { capabilities: {} },
    install = recordInstaller(stage, rec, "listing", "case_id", {
      case_id: "text",
      property: "text",
      price: "integer",
      stage: "text",
      search: "text",
      filter: "text",
      sort: "text",
      offset: "integer",
      size: "integer",
      rows: "text",
      total: "integer",
    });
  const fields = ["case_id", "property", "price", "stage"];
  install("record_listing", fields, fields, [
    ["write", "INSERT INTO listing VALUES(?1,?2,?3,?4) ON CONFLICT DO NOTHING"],
    [
      "read",
      "SELECT case_id,property,price,stage FROM listing WHERE case_id=?1 AND property=?2 AND price=?3 AND stage=?4",
    ],
  ]);
  install(
    "browse_sales",
    ["search", "filter", "sort", "offset", "size"],
    ["rows", "total"],
    [
      [
        "read",
        `WITH matching AS (
    SELECT * FROM listing WHERE instr(lower(property),lower(?1))>0 AND (?2='all' OR stage=?2)
  ), page AS (
    SELECT * FROM matching ORDER BY CASE WHEN ?3='price_asc' THEN price END ASC, CASE WHEN ?3='price_desc' THEN price END DESC, case_id ASC LIMIT ?5 OFFSET ?4
  ) SELECT (SELECT json_group_array(json_object('case_id',case_id,'property',property,'price',price,'stage',stage)) FROM page) rows,
    (SELECT count(*) FROM matching) total WHERE length(?1)<=80 AND ?2 IN ('all','listed','offer_received','sale_agreed') AND ?3 IN ('reference','price_asc','price_desc') AND ?4 BETWEEN 0 AND 10000 AND ?5 BETWEEN 1 AND 10`,
      ],
    ],
  );
  addOfferCoordination(stage, rec);
  const federated = process.argv[3] === "--federated-inbox";
  if (federated) {
    addPeerProposal(stage, rec);
    addEstateConsent(stage, rec);
    installEstateDates(stage, rec);
    installMilestoneReceipt(stage, rec);
  }
  write(join(stage, "records.json"), rec);
  write(join(stage, "application.json"), {
    $include: ["records.json"],
    schema_version: "1.0",
    version: "0.3.0",
    application_id: "estatefirm",
    exports: {
      pending_survey_offer: { protocols: [] },
      circulate_survey_offer: { protocols: [] },
      receive_survey_offer: { protocols: [] },
      browse_sales: { protocols: [] },
      record_listing: { protocols: [] },
    },
    capabilities: {},
  });
  const identities = participants(
    work,
    "willow-estate-firm",
    {
      estate_agent: {
        actor: "estate-agent",
        routes: [
          "browse_sales",
          "record_listing",
          "pending_survey_offer",
          "circulate_survey_offer",
        ],
      },
    },
    rec.capabilities,
  );
  if (!federated)
    identities.offer_delivery = {
      tenant: "willow-estate-firm",
      actor: "coordinator-price-delivery",
      scopes: [
        "invoke:receive_survey_offer",
        ...rec.capabilities.receive_survey_offer.permissions,
      ],
    };
  const inbox = federated
    ? firmInbox({
        tenant: "willow-estate-firm",
        peer: "buyer-firm",
        target: "receive_peer_proposal",
        folder: "estate-infrastructure",
        address: "127.0.0.1:49541",
        permissions: rec.capabilities.receive_peer_proposal.permissions,
      })
    : undefined;
  if (inbox) {
    identities.a2a_peer = inbox.identity;
    for (const { role, address, target, route } of [
      milestonePeer,
      ...decisionPeers.map((p) => ({
        ...p,
        target: p.role + "_price_decision",
        route: p.role + "_consent",
      })),
      ...datePeers.map((p) => ({
        ...p,
        target: p.role + "_date_proposal",
        route: p.role + "_calendar",
      })),
    ]) {
      const peer = firmInbox({
        tenant: inbox.identity.tenant,
        peer: role + "-firm",
        target,
        folder: "estate-infrastructure",
        address,
        route,
        permissions: rec.capabilities[target].permissions,
      });
      identities[route] = peer.identity;
      Object.assign(inbox.infrastructure.routes, peer.infrastructure.routes);
      provisionConnection(join(work, route + ".json"), peer.connection);
    }
  }
  await deployFirm(
    dir,
    stage,
    "willow-estate-firm",
    identities,
    () => inbox?.infrastructure,
  );
  if (inbox)
    provisionConnection(join(work, "buyer-peer.json"), inbox.connection);
  for (const [case_id, property, price, status] of [
    ["FG-CONV-001", "18 Willow Avenue", 62500000, "sale_agreed"],
    ["FG-EST-002", "7 Alder Walk", 39000000, "listed"],
    ["FG-EST-003", "2 Rowan Close", 41250000, "offer_received"],
    ["FG-EST-004", "11 Larch Mews", 36500000, "listed"],
  ]) {
    const result = await host(
      dir,
      "run",
      "estate_agent",
      "record_listing",
      "estatefirm.record_listing@1",
      { case_id, property, price, stage: status },
    );
    if (result.status !== "completed")
      throw Error("Signed listing intake failed: " + result.failure);
  }
  write(join(dir, "profile.json"), {
    actor: "operator",
    workspace_deployment: "deployment.json",
    ...(federated ? {parent_deliveries: {"receive":["a2a_peer","a2a","adapter.a2a@1"]}} : {}),
    components: ["RecordTable@1"],
    public: {
      ...Object.fromEntries(
        ["pending_survey_offer", "circulate_survey_offer"].map((r) => [
          "estatefirm." + r,
          [r, "estatefirm." + r + "@1"],
        ]),
      ),
      "estatefirm.browse_sales": ["browse_sales", "estatefirm.browse_sales@1"],
    },
  });
  console.log("Private estate portfolio ready with four signed listings");
} finally {
  rmSync(stage, { recursive: true, force: true });
}
