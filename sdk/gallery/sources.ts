import type { PresentationSource } from "@fastgentic/react";

const digest = "a".repeat(64);
const reviewed = "b".repeat(64);
const region = {
  id: "sample-review", parent: null, trace: "sample-trace", application_digest: digest,
  route: "review", contract: "sample.review@1", capability: "review",
  status: "waiting", revision: 2, attempt: 1, checkpoint_present: true,
  deadline: null, subscription: "review", event_cursor: 2,
};

const fixtures = {
  policy: { title: "Request policy", binding: {
    kind: "DocumentViewer", data: { text: "A second reviewer must confirm the revised delivery date." },
  } },
  changes: { title: "Delivery date comparison", binding: {
    kind: "DocumentComparison", data: { edits: [
      { kind: "deleted", text: "12 January" }, { kind: "inserted", text: "19 January" },
    ] },
  } },
  versions: { title: "Review document versions", binding: {
    kind: "DocumentVersionHistory", data: { original: digest, reviewed },
  } },
  progress: { title: "Request progress", binding: {
    kind: "ProcessTimeline", data: { current: "review", milestones: [
      { id: "received", label: "Received" }, { id: "review", label: "Review" },
      { id: "scheduled", label: "Scheduled" },
    ], exceptions: [{ id: "paused", label: "Review paused" }] },
  } },
  risk: { title: "Delivery risk", binding: {
    kind: "RiskAssessment", data: { record: {
      finding: "The proposed delivery date overlaps a service window.",
      decision: "Ask the service owner to confirm availability.",
      document: reviewed, execution: "sample-review",
    } },
  } },
  graph: { title: "Review execution graph", binding: {
    kind: "ExecutionGraph", data: { value: [region] },
  } },
  trace: { title: "Review trace", binding: {
    kind: "TraceTimeline", data: { value: [
      { id: "sample-event", kind: "Review requested", revision: 2, timestamp: "2026-01-07T09:00:00Z" },
    ] },
  } },
  artifact: { title: "Release metadata", binding: {
    kind: "ArtifactInspector", data: { value: {
      application_digest: digest, definition_sha256: reviewed, verified: true,
      profile: "Gallery fixture", capabilities: ["review", "schedule"],
    } },
  } },
  protocols: { title: "Protocol activity", binding: {
    kind: "ProtocolInspector", data: { value: [
      { id: "sample-call", protocol: "HTTP", version: "2", method: "POST", peer: "Fixture gateway",
        execution: "sample-review", status: 200, duration_ms: 14 },
    ] },
  } },
  metrics: { title: "Review service metrics", binding: {
    kind: "MetricsSummary", data: { value: [
      { name: "Page latency", unit: "ms", value: 14, samples: 1, source: "transient" },
    ] },
  } },
} satisfies Record<string, { title: string; binding: PresentationSource }>;

export const sourceKeys = Object.keys(fixtures);
export const sourceElements = Object.fromEntries(Object.entries(fixtures).map(([source, { title, binding }]) =>
  [source, { type: binding.kind, props: { title, source } }],
));
export const gallerySources = new Map<string, PresentationSource>(
  Object.entries(fixtures).map(([source, { binding }]) => [source, binding]),
);
