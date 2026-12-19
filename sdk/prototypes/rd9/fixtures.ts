import invoice from "./fixtures/invoice.json";
import serviceDesk from "./fixtures/service-desk.json";

const invoiceSpec = invoice.ui.workflow.spec;
const incidentSpec = serviceDesk.ui.incident.spec;
const invoiceActions = [
  { id: "approve", label: invoice.actions.approve.execution_event.label, reference: "1".repeat(64) },
  {
    id: "reject", label: invoice.actions.reject.execution_event.label, reference: "3".repeat(64),
    text_input: invoice.actions.reject.execution_event.text_input,
  },
];

export const workspaces = [
  {
    name: "Operations",
    team: "Accounts payable",
    user: "Morgan Lee",
    title: "Invoice review",
    topics: ["Invoice review", "Purchase exceptions", "Monthly reviews"],
    question: "Can you show invoice INV-2026-1042 from Northstar Studio?",
    answer: "Here’s the itemized invoice for PO-2081. The amount due is £1,800.00, including VAT.",
    task: "Review invoice",
    taskDetail: "INV-2026-1042 · Due 9 January",
    document: "Purchase order PO-2081",
    documentText: "Sample purchase order for design workshops, layout production and asset handover. The order subtotal is £1,500.00 before VAT.",
    actions: invoiceActions,
    spec: invoiceSpec,
    decisionPatches(action: string, reason?: string) {
      return [
        { op: "replace", path: "/elements/decision/props/rows/0/value", value: action === "reject" ? "Rejected" : "Approved" },
        { op: "replace", path: "/elements/decision/props/rows/1/value", value: reason ?? "Not applicable" },
      ];
    },
    followUp: "The three line items total £1,500.00 before VAT. Check the purchase order before approving the invoice.",
  },
  {
    name: "Service desk",
    team: "Support team",
    user: "Sam Rivera",
    title: "Incident handoff",
    topics: ["Incident handoff", "Escalation queue", "Weekly service review"],
    question: "What should the next shift watch after the checkout incident?",
    answer: "Checkout has recovered. The next shift should watch the payment error rate and reconcile the retry queue before closing the incident.",
    task: "Acknowledge the handoff",
    taskDetail: "INC-1048 · Payments API",
    document: "Payments recovery notes",
    documentText: "Sample recovery notes. Traffic moved to the backup provider at 10:54 UTC. Review the retry queue and compare provider confirmations before closing the incident.",
    actions: [{ id: "acknowledge", label: "Acknowledge handoff", reference: "2".repeat(64) }],
    spec: incidentSpec,
    decisionPatches(_action: string, _reason?: string) {
      return [{ op: "replace", path: "/elements/handoff/props/rows/0/value", value: "Acknowledged" }];
    },
    followUp: "Watch checkout errors through 11:30 UTC. If they exceed 1% for five minutes, page Payments On-Call.",
  },
] as const;
