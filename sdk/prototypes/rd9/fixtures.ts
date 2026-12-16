type Detail = { label: string; value: string };

function review(title: string, description: string, rows: Detail[], status: string, action?: string) {
  return {
    root: "card",
    elements: {
      card: { type: "Card", props: { title, description }, children: action ? ["status", "details", "action"] : ["status", "details"] },
      status: { type: "StatusBadge", props: { label: status, tone: action ? "warning" : "success" } },
      details: { type: "RecordDetail", props: { title: "Review details", rows } },
      ...(action ? { action: { type: "ActionButton", props: { actionId: action }, on: { press: { action } } } } : {}),
    },
  };
}

export const workspaces = [
  {
    name: "Operations",
    team: "Procurement team",
    user: "Morgan Lee",
    title: "Supplier onboarding",
    topics: ["Supplier onboarding", "Purchase exceptions", "Monthly reviews"],
    question: "What’s still outstanding before we can onboard Northstar?",
    answer: "Northstar is nearly ready. The tax form and insurance are verified. The supply agreement is the last item waiting for review.",
    task: "Review supply agreement",
    taskDetail: "Northstar Studio · Procurement",
    document: "Northstar supply agreement",
    documentText: "Sample agreement. Northstar Studio will provide the materials listed in the purchase schedule. Delivery terms require procurement review before onboarding can continue.",
    action: { id: "review", label: "Mark agreement reviewed", reference: "1".repeat(64) },
    spec: review("Northstar Studio", "Vendor onboarding", [
      { label: "Tax form", value: "Verified" },
      { label: "Insurance", value: "Verified" },
      { label: "Supply agreement", value: "Needs review" },
    ], "Awaiting review", "review"),
    completedSpec: review("Northstar Studio", "Vendor onboarding", [
      { label: "Tax form", value: "Verified" },
      { label: "Insurance", value: "Verified" },
      { label: "Supply agreement", value: "Reviewed" },
    ], "Review complete"),
    followUp: "The supply agreement is the remaining approval. Open the agreement from Sources to review the sample terms.",
  },
  {
    name: "Service desk",
    team: "Support team",
    user: "Sam Rivera",
    title: "Incident handoff",
    topics: ["Incident handoff", "Escalation queue", "Weekly service review"],
    question: "Is the handoff ready for the next shift?",
    answer: "The service is stable and the recovery notes are attached. The incoming lead still needs to acknowledge the handoff.",
    task: "Acknowledge the handoff",
    taskDetail: "Service incident · Support",
    document: "Incident recovery notes",
    documentText: "Sample incident notes. The primary service recovered after traffic was redirected. The incoming shift should verify that the error rate remains stable.",
    action: { id: "handoff", label: "Acknowledge handoff", reference: "2".repeat(64) },
    spec: review("Shift handoff", "Service incident", [
      { label: "Service health", value: "Stable" },
      { label: "Recovery notes", value: "Attached" },
      { label: "Incoming lead", value: "Awaiting acknowledgement" },
    ], "Ready for handoff", "handoff"),
    completedSpec: review("Shift handoff", "Service incident", [
      { label: "Service health", value: "Stable" },
      { label: "Recovery notes", value: "Attached" },
      { label: "Incoming lead", value: "Acknowledged" },
    ], "Handoff complete"),
    followUp: "The service is stable. Confirm the handoff and use Sources to review the recovery notes.",
  },
] as const;
