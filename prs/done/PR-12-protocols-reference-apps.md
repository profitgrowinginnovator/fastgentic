# PR-12 — Additional adapters and reference applications

The [PC-12 scheduler schema](../PRs/PC-12-interfaces.md#scheduler-schema) is follow-up scope for the shared interfaces. This historical milestone did not qualify scheduling.

## Objective and prerequisite
Deliver the additional adapters and reference applications milestone of Fastgentic v4. Prerequisite: PR-11. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Register A2A and AG-UI adapters; build network assistant with topology SoR, playbook RAG, incident agent, diagnostics, field engineer human work and external MCP. Complete invoice and conveyancing regression suites.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
No new native host imports for supported adapters; explicit delegation permissions; no client compatibility claims without tests.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Add adapter with unchanged host digest; test cross-app delegation, cancellation, streaming, authorization, load and security; run all three apps on same host; publish compatibility matrix.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- All three reference apps execute; architectural invariants and operational evidence recorded; remaining gaps explicit.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No claim of universal client support or production readiness without gates.

## Definition of done and handoff
Create `docs/evidence/PR-12.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
