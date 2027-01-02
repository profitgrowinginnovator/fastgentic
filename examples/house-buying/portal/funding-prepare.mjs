import {
  configureReadiness,
  installReadiness,
} from "../../federation/readiness.mjs";
import {
  installClientView,
  priceReader,
} from "../../federation/client-catalogue.mjs";
import {
  installGiftAssistant,
  configureGiftAssistant,
} from "../../federation/gift-assistant.mjs";
import {
  installClientTerms,
  clientInbox,
} from "../../federation/client-terms.mjs";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { buyerFirm } from "../buyerfunding/firm.mjs";
import {
  fundingInfrastructure,
  giftFlow,
  claimRoutes,
} from "./gift-workforce.mjs";
import { installReviewSupport } from "./review-support.mjs";
import { installFundingSources } from "./funding-source.mjs";
import { installFundingAgreement } from "./funding-agreement.mjs";
import { installGiftRecords } from "./gift-records.mjs";
import { participants } from "./credentials.mjs";
import { assets, write } from "../../travel/runtime.mjs";
process.umask(0o077);
if (!process.argv[2]) throw Error("Supply a new private workspace directory");
const work = resolve(process.argv[2]),
  firm = join(work, "buyerfunding"),
  stage = join(work, "authoring");
if (
  !["definition.json", "lock.json", "infrastructure.wasm"].every((name) =>
    existsSync(join(assets, "pr-09/audited-profile", name)),
  )
)
  throw Error(
    "Missing audited workforce profile. Run node examples/build.mjs audited-workforce with the PR-17 source example toolchain.",
  );
mkdirSync(work, { mode: 0o700 });
try {
  writeFileSync(join(work, ".gitignore"), "*\n");
  const read = "settlement_calculate",
    propose = "offer_propose_revision";
  const federated = process.argv[3] === "--federated-inbox";
  const clientActions = federated
    ? [
        "read_circulation",
        "instruct_estate",
        "current_date_instruction",
        "share_completion_day",
        "gift_request",
        "approve_gift_share",
        "revoke_gift_share",
      ]
    : [];
  let terms;
  await buyerFirm(
    firm,
    stage,
    (tenant, caps) => {
      const ids = participants(
        work,
        tenant,
        {
          aml_specialist: {
            actor: "gift-review-specialist",
            routes: [
              read,
              "current_funding_offer",
              "read_gift_support",
              "review_requirement",
              "clear_gift",
            ],
          },
          funding_officer: {
            actor: "funding-verifier",
            routes: [
              read,
              "current_funding_offer",
              "confirm_source",
              "buyer_readiness",
            ],
          },
          buyer: {
            actor: "sarah",
            routes: [
              read,
              "current_funding_offer",
              "upload_gift",
              ...clientActions,
            ],
          },
          buyer_firm: {
            actor: "buyer-conveyancer",
            routes: [
              read,
              "current_funding_offer",
              "read_legal_support",
              "review_requirement",
              "clear_finding",
              propose,
              "read_gift",
              "buyer_readiness",
            ],
          },
        },
        caps,
      );
      for (const name of ["gift_inbox", "gift_claim"])
        ids.buyer_firm.scopes = [
          ...new Set([
            ...ids.buyer_firm.scopes,
            "invoke:workforce",
            "fs:workforce",
            ...claimRoutes[name],
          ]),
        ];
      ids.agreement_delivery = {
        tenant,
        actor: "coordinator-agreement-delivery",
        scopes: [
          "invoke:receive_agreement",
          ...caps.receive_agreement.permissions,
        ],
      };
      ids.support_delivery = {
        tenant,
        actor: "private-evidence-collector",
        scopes: ["invoke:receive_support", ...caps.receive_support.permissions],
      };
      if (federated) {
        terms = clientInbox(
          work,
          tenant,
          caps.receive_circulation.permissions,
          "buyer",
        );
        ids.estate_circulation = terms.identity;
        configureReadiness(work, terms, caps, ids, "buyer", process.argv[4]);
        ids.price_reader = priceReader(work, terms, caps, tenant);
        ids.gift_processor = {
          tenant,
          actor: "buyer-gift-intake",
          scopes: ["invoke:upload_gift", ...caps.upload_gift.permissions],
        };
        ids.gift_assistant = configureGiftAssistant(work, terms, caps, tenant);
      }
      return ids;
    },
    (stage, def) => {
      if (federated) installClientTerms(stage, def);
      if (federated && process.argv[4]) installReadiness(stage, def);
      installFundingAgreement(stage, def);
      installFundingSources(stage, def);
      installReviewSupport(stage, def);
      const fixtureHex = installGiftRecords(stage, def);
      if (federated) {
        installGiftAssistant(stage, def);
        installClientView(stage, def, "compare_estate_offer");
      }
      const caps = def.capabilities;
      caps.store_gift = caps.upload_gift;
      caps.upload_gift = giftFlow(
        caps.store_gift,
        caps.link_gift_task,
        fixtureHex,
      );
    },
    (dir, tenant) => {
      const infra = fundingInfrastructure(dir, tenant);
      if (terms) {
        infra.source = terms.infrastructure.source;
        infra.expiryMs = terms.infrastructure.expiryMs;
        Object.assign(infra.routes, terms.infrastructure.routes);
      }
      return infra;
    },
  );
  write(join(firm, "profile.json"), {
    actor: "operator",
    workspace_deployment: "deployment.json",
    parent_deliveries: {"agreement":["agreement_delivery","receive_agreement","buyerfunding.receive_agreement@1"]},
    components: [
      "HumanTaskInbox@1",
      "TaskDetail@1",
      "FileUpload@1",
      "RecordDetail@1",
      "FinancialBreakdown@1",
    ],
    workforce_review: ["workforce", "workforce.claim@1", "workforce:list"],
    public: {
      ...Object.fromEntries(
        [
          read,
          "current_funding_offer",
          ...clientActions,
          "confirm_source",
          "read_legal_support",
          "read_gift_support",
          "review_requirement",
          "clear_finding",
          "clear_gift",
          propose,
          "upload_gift",
          "read_gift",
          "buyer_readiness",
        ].map((r) => ["buyerfunding." + r, [r, "buyerfunding." + r + "@1"]]),
      ),
    },
  });
  console.log("Private buyer funding workspace ready", work);
} catch (error) {
  rmSync(work, { recursive: true, force: true });
  throw error;
} finally {
  rmSync(stage, { recursive: true, force: true });
}
