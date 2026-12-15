# ADR 0038 — Compose durable children and independent decisions in signed flows

Status: accepted for the local RD-5 implementation. Milestone qualification is
tracked in the [RD-5 evidence](../evidence/PR-RD-5.md).

## Decision

A typed flow may declare an explicit top-level child call and an independent
human choice. This extends the flow configuration described in
[ADR 0008](0008-multiple-capabilities.md). Ordinary calls and existing
human-choice definitions retain their behavior.

A durable child imports the existing execution-delegation interface. The
parent's current actor needs both invoke and delegate grants. The child's
signed manifest must admit the requested scope subset, and the child remains
pinned to its signed digest. Before consuming the result, the parent checks the
current caller's grants and the recorded child identity. External event
producers cannot deliver to reserved child subscriptions.

The store orders child completion against timer dispatch in its transaction.
A timer that wins the join fences unfinished descendants. A terminal parent
failure also fences unfinished descendants. Both preserve in-flight effect
intents as unknown for operator reconciliation. An already completed child is
preserved. Pending results and checkpoint data remain subject to existing
execution-store bounds. Effect receipts retain their existing byte-array
encoding and may hold up to 48,000 bytes of valid JSON. Every receipt must
also fit in the existing 64,000-byte replay envelope. Execution input, output
and delivery limits are unchanged.

Independent human choices compare the signed assignment with the execution
owner. The execution store checks the authenticated delivery principal's grant
and the expected revision. The flow verifies the producer and the typed
choice before proceeding.

An existing signed tool policy can name an installed model carrier. The
profile, permission and provider checks described in
[ADR 0027](0027-unified-model-config-secrets.md) continue to govern the request.
The operator binds network endpoints and credentials at deployment. This
allows completion and retrieval to use distinct Rig-backed profiles without
adding a model SDK or expanding the guest ABI.

A policy with an empty tool set declares a zero tool budget. It uses the same
Rig request path for a single model response, with no permitted tool proposals
or tool continuation. Existing tool-enabled policies retain their budgets and
per-tool checks.
