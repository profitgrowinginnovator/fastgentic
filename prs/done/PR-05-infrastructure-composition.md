# PR-05 — Composed local infrastructure

## Objective and prerequisite
Deliver the composed local infrastructure milestone of Fastgentic v4. Prerequisite: PR-04. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Compose local SQL/execution store, queue, artifacts, secrets and HTTP adapter into one signed infrastructure component; define profile bindings and scoped instances.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
One artifact does not imply one privileged instance; host-mediated dispatch; native bridges only with reviewed ADR.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Swap a compatible provider without rebuilding host; test concurrent adapter-to-app-to-provider calls, resource ownership, scoped egress, restart and provider failure.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Signed infrastructure artifact works; unchanged host digest; compatible provider swap demonstrated.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No enterprise provider matrix yet.

## Definition of done and handoff
Create `docs/evidence/PR-05.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
