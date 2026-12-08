# PR-03 — Generic compiler and extension registry

## Objective and prerequisite
Deliver the generic compiler and extension registry milestone of Fastgentic v4. Prerequisite: PR-02. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Implement canonical JSON, modular source resolution, manifest discovery, schema validation, locked digests, sandboxed optional lowering, WAC composition and export-definition.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
No fixed capability-kind switch; no arbitrary native build hooks; no secrets in definitions; canonical byte equality.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Add toy extension using manifest and component only; reject unknown kinds, malformed schemas, incompatible WIT, missing dependencies and digest mismatch; repeat builds in pinned environment.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- New capability compiles with unchanged host and generic compiler digests; exact canonical export; reproducible artifact or documented blocker.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No full visual designer.

## Definition of done and handoff
Create `docs/evidence/PR-03.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
