# PR-06 — Flows and SoRLa

## Objective and prerequisite
Deliver the flows and sorla milestone of Fastgentic v4. Prerequisite: PR-05. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Register flow and SoRLa kinds; implement typed branching, bounded loops, child calls, entities, relationships, explicit queries/commands, transactions, output mappings and migrations. Build invoice intake/validation slice.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
Portable SQL subset; explicit effects; no arbitrary SQL from agents; reject incomplete mappings rather than silently repair.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Compile multi-flow app; test invalid schemas, missing output mappings, read/write classification, transaction rollback, migration compatibility and restart.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Invoice slice runs in one WASM with typed records and validated outputs.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No distributed transaction coordinator.

## Definition of done and handoff
Create `docs/evidence/PR-06.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
