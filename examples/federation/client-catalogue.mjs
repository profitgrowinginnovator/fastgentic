import { recordInstaller } from "../house-buying/portal/record-installer.mjs";
import { assistantListener } from "./assistant-listener.mjs";
const specs = {
  compare_estate_offer: {
    component: "OfferComparison@1",
    title: "Survey offer comparison",
    acceptedLabel: "Accepted by the buyer firm",
    proposedLabel: "Circulated by the estate firm",
    fields: [{ field: "price_pence", label: "Price", format: "gbp-pence" }],
  },
  review_seller_calendar: {
    component: "DateNegotiator@1",
    title: "Seller completion dates",
    proposals: [
      { field: "day", label: "Seller’s current instruction" },
      { field: "suggested_day", label: "Suggestion sent in this session" },
    ],
    agreedField: "agreed_day",
    awaiting: "The estate firm confirms joint agreement separately.",
    agreed: "Agreed day",
    missing: "No current instruction",
    dayLabel: "Case day",
    inputLabel: "Suggest a case day",
    submitLabel: "Request seller review",
  },
};
const definitions = {
  compare_estate_offer: {
    application: "buyerfunding",
    entity: "offer",
    columns: [
      "accepted_revision",
      "accepted_price",
      "proposed_revision",
      "proposed_price",
    ],
    sql: `SELECT o.revision accepted_revision,o.price_pence accepted_price,t.revision proposed_revision,t.price_pence proposed_price FROM offer o JOIN client_terms t USING(case_id) WHERE o.case_id=?1 AND o.status='accepted' AND t.revision>o.revision AND t.revision=(SELECT max(revision) FROM client_terms WHERE case_id=?1)`,
    description:
      "Compare the assigned buyer firm's accepted price and the estate firm's current circulated proposal.",
  },
};
export function installClientView(stage, records, name) {
  const { entity, columns, sql } = definitions[name];
  const fields = {
    case_id: "text",
    ...Object.fromEntries(columns.map((k) => [k, "integer"])),
  };
  recordInstaller(
    stage,
    records,
    entity,
    "case_id",
    fields,
  )(name, ["case_id"], columns, [["read", sql]]);
}
export function datePresentation(integrity) {
  return {
    spec: specs.review_seller_calendar,
    integrity,
    action: "suggest_client_day",
  };
}
export function catalogueTool(name, integrity) {
  const { application, columns, description } = definitions[name],
    spec = specs[name];
  return {
    name,
    contract: application + "." + name + "@1",
    description,
    bound_input: { case_id: "FG-CONV-001" },
    schema: { type: "object", additionalProperties: false, properties: {} },
    output: {
      type: "object",
      properties: Object.fromEntries(
        columns.map((k) => [k, { type: "integer" }]),
      ),
      required: columns,
      additionalProperties: false,
    },
    catalogue_view: {
      spec,
      integrity,
    },
  };
}
export function priceReader(work, inbox, caps, tenant) {
  return assistantListener(work, inbox, caps, {
    tenant,
    route: "price_reader",
    address: "127.0.0.1:49554",
    actor: "assigned-buyer-price-reader",
    tools: ["compare_estate_offer"],
  });
}
