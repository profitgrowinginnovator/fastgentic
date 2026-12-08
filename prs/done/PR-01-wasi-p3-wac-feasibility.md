# PR-01 — P3 and WAC feasibility

## Objective and prerequisite
Deliver the p3 and wac feasibility milestone of Fastgentic v4. Prerequisite: PR-00. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Build two real Rust P3 components with async imports/exports; compose with WAC; exercise stream backpressure, cancellation, nested host dispatch across stores, TCP/TLS and filesystem primitives. Pin compatible tools.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
No silent P2 fallback; isolate unsupported libraries; test separate stores and avoid holding locks across await.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Run actual composed artifact; slow consumer, disconnect, timeout, concurrent nested calls, denied network/filesystem; measure cold start, memory and latency.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Working P3 composition and evidence of each primitive, or explicit blocked gate with minimal alternatives.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No production provider or full kernel.

## Definition of done and handoff
Create `docs/evidence/PR-01.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
