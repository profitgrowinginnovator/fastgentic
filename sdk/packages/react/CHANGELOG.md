# Changelog

## 0.1.0

Initial internal qualification of the signed AG-UI network example.

## Unreleased

Add versioned `ExecutionDetail@1` schema and read-only journal presentation.
Add authenticated on-demand `FastgenticExecutionInspector` with refresh, total
read deadline and snapshot clearing on client or execution change.

Add `ExecutionGraph@1`, `TraceTimeline@1`, `ArtifactInspector@1`,
`ProtocolInspector@1` and `MetricsSummary@1` with bounded validation, accessible
filtering and explicit missing data. Pending/unknown effect journals explain
that authoritative reconciliation is required before retrying a business action.
