import { installLegalLeases } from "../../federation/readiness-lease.mjs";
// The coordinator flow, the five role views and the key receipt share one signed application.
import {
  appendFileSync,
  cpSync,
  mkdtempSync,
  readFileSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { read, write } from "../../travel/runtime.mjs";
import { prepare } from "../coordinator/session.mjs";
import { addDateProposals } from "./date-records.mjs";
import { addOfferInbox } from "./offer-records.mjs";
import { issueCredentials } from "./credentials.mjs";

import { installLinkedProposal } from "../../federation/linked-proposal.mjs";

export async function prepareCaseWorkspace(
  work,
  createCase = false,
  federated = false,
) {
  const stage = mkdtempSync(join(work, "authoring-"));
  const dir = join(work, "coordinator");
  const source = fileURLToPath(new URL("../coordinator/", import.meta.url));
  try {
    for (const name of [
      "records.json",
      "application.json",
      "schema.sql",
      "statements",
    ])
      cpSync(join(source, name), join(stage, name), { recursive: true });
    appendFileSync(
      join(stage, "schema.sql"),
      `
CREATE TRIGGER portal_assigned_sale BEFORE INSERT ON sale
WHEN NEW.case_id <> 'FG-CONV-001' BEGIN SELECT RAISE(ABORT,'unassigned case'); END;
`,
    );
    const definitions = read(join(stage, "records.json"));
    const view = structuredClone(definitions.capabilities.case_status);
    view.permissions = view.permissions
      .map((s) => s.replace("case_status_get", "assigned_case_get"))
      .sort();
    view.config.statements[0].id = "assigned_case_get";
    for (const field of ["keys_released", "sequence", "exchange_ready"]) {
      view.config.statements[0].columns.push(field);
      view.config.entities.sale.fields[field] = "integer";
      view.config.output_types[field] = "integer";
      view.config.outputs[field] = field;
    }
    definitions.capabilities.assigned_case = view;
    delete definitions.capabilities.receive_proposal;
    installLinkedProposal(stage, definitions, true);
    addOfferInbox(stage, definitions);
    addDateProposals(stage, definitions);
    appendFileSync(
      join(stage, "schema.sql"),
      readFileSync(new URL("./case-cursor.sql", import.meta.url)),
    );
    appendFileSync(
      join(stage, "schema.sql"),
      readFileSync(new URL("./exchange-ready.sql", import.meta.url)),
    );
    cpSync(
      fileURLToPath(new URL("./exchange-set.sql", import.meta.url)),
      join(stage, "statements/exchange_set.sql"),
    );
    if (federated) installLegalLeases(stage, definitions);
    write(join(stage, "records.json"), definitions);
    cpSync(
      fileURLToPath(new URL("assigned_case_get.sql", import.meta.url)),
      join(stage, "statements/assigned_case_get.sql"),
    );
    const app = read(join(stage, "application.json"));
    const routes = [
      "create_case",
      "assigned_case",
      "release_keys",
      "exchange",
      "reconcile",
      "date_reached",
      "confirm_funds",
      "complete",
      "register",
      "report_fraud",
      "verify_payee",
      "date_proposals",
      "buyer_suggest_date",
      "seller_suggest_date",
      ...["buyer", "seller"].flatMap((r) => [
        r + "_offer_request",
        r + "_offer_response",
        r + "_offer_receipt",
      ]),
    ];
    // Browser-only exports need no protocol advertisement. Keep the canonical definition
    // within the existing 64 KiB compiler contract rather than raising a native limit.
    for (const route of routes) app.exports[route] = {};
    write(join(stage, "application.json"), app);
    const participants = [
      "buyer",
      "seller",
      "buyer_firm",
      "seller_firm",
      "estate_agent",
    ];
    const operators = [
      "coordinator",
      "settlement_clerk",
      "clock",
      "funds_verifier",
      "risk_officer",
      "independent_verifier",
      "registrar",
    ];
    await prepare(dir, {
      source: stage,
      createCase,
      configureIdentities(identities) {
        const tenant = identities.engine.tenant;
        identities.operator = { actor: "operator", tenant, scopes: [] };
        identities.offer_dispatch = {
          actor: "offer-dispatch",
          tenant,
          scopes: [
            "invoke:publish_offer_request",
            ...definitions.capabilities.publish_offer_request.permissions,
          ],
        };
        for (const role of operators) {
          identities[role].scopes = [
            ...new Set([
              ...identities[role].scopes,
              "invoke:assigned_case",
              ...view.permissions,
            ]),
          ];
        }
        for (const role of participants) {
          const actor = identities[role] ?? { actor: role, tenant, scopes: [] };
          actor.scopes = [
            ...new Set([
              ...actor.scopes,
              "invoke:assigned_case",
              ...view.permissions,
              "invoke:date_proposals",
              ...definitions.capabilities.date_proposals.permissions,
            ]),
          ];
          if (["buyer", "seller"].includes(role)) {
            for (const suffix of [
              "_offer_request",
              "_offer_response",
              "_offer_receipt",
              "_suggest_date",
            ]) {
              const route = role + suffix;
              actor.scopes = [
                ...new Set([
                  ...actor.scopes,
                  "invoke:" + route,
                  ...definitions.capabilities[route].permissions,
                ]),
              ];
            }
          }
          identities[role] = actor;
        }
      },
    });
    issueCredentials(work, [...participants, ...operators]);
    write(join(dir, "profile.json"), {
      actor: "operator",
      workspace_deployment: "deployment.json",
      parent_deliveries: {
        proposal: ["buyerfirm","record_buyer_offer","coordinator.record_buyer_offer@1"],
        agreement: ["engine","agree","coordinator.agree@1"],
        publish: ["offer_dispatch","publish_offer_request","coordinator.publish_offer_request@1"],
        resume: ["engine","$resume","execution"],
        buyer_event: ["buyer","$deliver","buyer_acceptance"],
        seller_event: ["seller","$deliver","seller_acceptance"],
        buyer_instruction: ["buyer", "instruct_buyer", "coordinator.instruct_buyer@1"],
        seller_instruction: ["seller", "instruct_seller", "coordinator.instruct_seller@1"],
      },
      public: Object.fromEntries(
        routes.map((r) => ["coordinator." + r, [r, "coordinator." + r + "@1"]]),
      ),
      components: [
        "RecordDetail@1",
        "TaskActions@1",
        "FinancialBreakdown@1",
        "DynamicForm@1",
        "DateNegotiator@1",
        "ProcessTimeline@1",
        "MilestoneSummary@1",
        "NotificationList@1",
        "StatusSummary@1",
        "OfferComparison@1",
      ],
    });
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}
