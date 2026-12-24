# First-class JSON-render catalogue

Use the installed/upgraded, explicitly pinned Vercel JSON-render core and platform renderers. Confirm their actual API in the checkout; do not create an incompatible parallel schema. A shared versioned catalogue describes props, data binding, child slots, supported actions, platform renderers, accessibility, resource budgets and fallback. App definitions may choose approved components, configure them and compose trees. Runtime-generated specs use the same contracts. Theme tokens, typography, responsive spacing and design system belong to the reusable renderer; no arbitrary remote scripts, CSS or HTML.

| Group | First-class reusable components |
|---|---|
| Layout/content | Stack, Grid, Card, Tabs, Accordion, Heading, Markdown (sanitised), StatusBadge |
| Data | DataTable (paging, sort, filters), RecordDetail, SearchableList, MasterDetail, KeyValue |
| Analytics | KPI, BarChart, LineChart, Pie/Donut, FinancialBreakdown |
| Process | ProcessTimeline, MilestoneTracker, Kanban, ExecutionStatus |
| Documents | DocumentViewer, DocumentVersionHistory, DocumentComparison, DocumentEditor, FileUpload |
| Signatures | SignatureRequest, SigningReview, SignatureReceipt (real authenticated provider or labelled test) |
| Human work | TaskInbox, TaskDetail, ApprovalRequest, DelegationPanel, Assignment |
| Commercial | Quote/Invoice summary, OfferComparison, PriceBreakdown, DateNegotiator |
| Knowledge/AI | CitationList, EvidencePanel, RiskAssessment, Recommendation, ToolProgress |
| Forms | DynamicForm, DatePicker, Select, Confirmation, Error/Empty/Loading states |
| Collaboration | Conversation, Comments, ParticipantList, Notifications |
| Operations | NetworkTopology, IncidentSummary, ExecutionGraph, TraceTimeline, ArtifactInspector, ProtocolInspector, MetricsSummary |

Implement in batches driven by examples; reuse existing SDK components, not a wholesale rewrite. Use upstream primitives where appropriate. All data has authorised source and schema; avoid materialising entire databases; page on server. Every mutation uses a typed action reference with server-issued context, principal, idempotency key and expected revision. Signing binds exact document digest and user intent; the frontend never invents a receipt. Sensitive content never streams to a client before authorisation. Specs may contain safe data bindings and nested slots, not arbitrary expressions or callable code. Validate depth, node count, bytes, URLs, data types and action declarations, fail safely to plain text/structured fallback. No inference required to render deterministic specs.

Contract tests cover nested composition, partial updates, reconnect/replay, malformed specs, unsupported versions, cross-platform fallback, accessibility (keyboard, screen reader, contrast, reduced motion), mobile layouts, dark/light themes, localisation and error states. Maintain a generic gallery with real rendering and safe fixture data; visual regression screenshots for representative business experiences. React Native uses the same logical catalogue; complex editors may open an authorised secure browser workspace. MCP Apps uses the same catalogue where negotiated; plain MCP clients receive structured/text fallback. No domain-specific frontend is needed for any standard application.

See DESIGN.md for the mandatory shared visual system, responsive and accessibility targets, screenshot matrix and release gates. Catalogue changes must not require domain-specific styling.

A signed `PagedTable` can read up to 25 records per request from a pinned
SoR capability. A read-only statement may bind text parameters named
`$tenant` and `$actor` to the kernel invocation context. They are distinct
from request inputs. Apply those predicates before the keyset cursor and
limit when serving assigned records.

## Operator workspace

The shared React SDK exposes FastgenticOperations and operations.css. Its bounded JSON-render registry composes Workspace, Summary and Records for authenticated Explorer sources and reuses AuditTimeline@1. This operator surface is outside the untrusted application catalogue. It accepts no executable actions from observed workflows. See [operator history](CONTRACTS.md#operator-history-and-metrics).

### Reviewer workspace

A workforce screen supplies an ordinary catalogue spec and action references
to webchat. Queue cards, counts, due status, evidence, decision controls and
history use the same shared components as other signed presentations. A
decision with typed input uses the existing form renderer. The provider
validates the selected form against the signed policy. A reference is valid
only for the current authorized view. Queue configuration cannot grant
access. See [human work](HUMAN_WORK.md#authoring-a-shared-queue).

### Schedules

Enable `schedules` on `FastgenticWebchat` to display a schedule board beside the assistant, or use `FastgenticSchedules` on its own. Both use the same SDK and stylesheet. The trusted workspace profile selects chart and records sections in display order. The run chart counts UTC days and separates completed, waiting and failed deliveries. The list exposes authorised controls, next run, history and failure detail. Cancellation requires confirmation. The board cannot edit the signed target, change grants or approve a human task. See the [workspace profile](crates/events/README.md#workspace-profile).

### Webchat actions after a summary

[ActionSection@1](sdk/embed/README.md#actions-beneath-a-summary) composes TaskActions@1 and FileUpload@1 in the authenticated web workspace. A completed, revision-matched presentation supplies up to twelve task offers and one optional requested upload. The shared webchat binds commands to the active read. Historical presentations and generated content cannot issue workspace commands. The profile is optional. Clients without this workspace feature retain their existing task bindings.

## Portable demo inputs

The [deployment contract](docs/operations/self-describing-demos.md) adds no application-specific renderer. Workforce screens can request the single selector `@authorized` to discover queues from current principal grants. The provider reapplies assignment, clearance and revision checks before returning work.
