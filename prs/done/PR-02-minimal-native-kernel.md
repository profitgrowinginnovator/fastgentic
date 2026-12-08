# PR-02 — Minimal native kernel and contracts

## Objective and prerequisite
Deliver the minimal native kernel and contracts milestone of Fastgentic v4. Prerequisite: PR-01. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Implement real versioned WIT, component loading, signature verification, trusted actor context, scoped grants, bounded generic dispatch, lifecycle and resource limits. Establish Cargo dependency allowlist.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
No vendor or capability-kind branches; no guest-supplied trusted identity; no raw cross-store handles.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Test valid/invalid signatures, tampering, unknown contracts, cross-tenant calls, fuel/memory limits, cancellation, reentrancy and denied egress.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Signed sample component executes; negative tests fail closed; host digest and dependency inventory recorded.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No full orchestration or vendor integrations.

## Definition of done and handoff
Create `docs/evidence/PR-02.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
