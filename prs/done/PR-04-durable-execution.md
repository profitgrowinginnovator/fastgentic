# PR-04 — Durable execution and effect journal

## Objective and prerequisite
Deliver the durable execution and effect journal milestone of Fastgentic v4. Prerequisite: PR-03. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Implement SQLite-backed execution records, revisions, leases/fencing, checkpoint transitions, atomic outbox, durable timers, child calls, retries and cancellation. Journal intent and receipt around external effects.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
Do not persist WASM stacks/futures; unknown external effects require reconciliation; generic lifecycle only.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Kill process before/after effect and checkpoint; duplicate event, expired lease, concurrent claim, cancellation, timer wakeup and child completion; simulate external success with lost receipt.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Restart resumes correct version; no blind retry of ambiguous effects; atomic transitions and stale fences rejected.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No universal exactly-once claim.

## Definition of done and handoff
Create `docs/evidence/PR-04.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
