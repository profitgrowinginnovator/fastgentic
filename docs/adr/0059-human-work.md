# 0059 · Human work as a signed flow step

Proposed for local qualification, 20 December 2026.

A parent execution may wait beyond a browser session, worker assignment or
gateway restart. A callback carrying a decision cannot establish who approved
which proposal. A separate native application for each queue would duplicate
the most sensitive checks and complicate recovery.

## Decision

Use the existing flow component, provider invocation, authenticated context,
SQLite workforce directory, webchat catalogue and durable wait store. No new
WIT interfaces, kernel abstractions, native routes or platform dependencies.
The signed work policy determines which queue can act on a proposal. Start
requires a grant for the exact policy digest. The task key is scoped by tenant,
parent execution and step. The requester cannot vote. An explicit assignment
must meet the same eligibility and capacity checks as a claim.

A provider transaction writes the work revision, audit entry and optional
terminal event together. Action references bind to the current view. Claim,
delegate and decide are rechecked under the write transaction. Escalation
starts a new quorum while preserving prior votes in the audit. Replacing the
proposal cancels the old task. A new parent is required for new terms.

The event subscription and durable timer are prompts to read authoritative
state. Neither supplies a decision. Collection checks the requester, policy,
current evidence, active reviewers and agreement of the stored event with
the final task and audit. The flow checks its own task, proposal and policy
before it consumes the receipt. A rejection is a typed business result.
Cancellation and expiry fail the step. A missing or contradictory receipt
cannot release an effect. This guarantees one local terminal event per task.
External effects still require their own idempotency and recovery contract.

## Operating limits

Use a single owner for the writable database. The trusted directory and
evidence projection must exist before admission. Receipt verification assumes
an intact provider store and a trusted host. It cannot prove an independent
firm signed the original document. Keep signed document workflows pinned
until the migration proves that separately.

Reconciliation is bounded by the earlier of the next deadline and the
timeout divided by 1024, rounded up and clamped to 5 seconds through one
hour. The scheduler must run. Disabled scheduling can leave tasks waiting.
A revoked approver can prevent collection and requires reconciliation.
Rollback stops new admissions and keeps the old guest, audit, permissions
and store accessible to pinned executions. Never downgrade a live database
by dropping work tables or replaying completed actions.
