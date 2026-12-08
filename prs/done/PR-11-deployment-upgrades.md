# PR-11 — Deployment, upgrades and offline operation

## Objective and prerequisite
Deliver the deployment, upgrades and offline operation milestone of Fastgentic v4. Prerequisite: PR-10. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Build signed OCI and offline packages, local/cloud/sovereign profiles, external durable wakeup for scale-to-zero, version pinning, compatible migrations, canary/rollback and backup/restore.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
No mandatory internet access; rollback does not imply database reversal; retain active application versions and trust roots.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Deploy locally; test offline network denial, restart, wakeup, v1 waiting while v2 starts, rollback, restore, tampered package and incompatible schema. Measure resource usage and throughput.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Reproducible package and lifecycle evidence; actual cloud validation or clearly blocked external gate.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No external deployment without approval.

## Definition of done and handoff
Create `docs/evidence/PR-11.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
