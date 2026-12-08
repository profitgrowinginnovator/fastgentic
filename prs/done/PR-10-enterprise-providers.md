# PR-10 — Enterprise infrastructure providers

## Objective and prerequisite
Deliver the enterprise infrastructure providers milestone of Fastgentic v4. Prerequisite: PR-09. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Implement PostgreSQL, external queue, storage, secrets and LLM profile providers; TLS, pooling, bounded retries, OIDC and constrained delegated identity. Reuse local provider conformance suites.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
No vendor code in kernel; credentials injected securely; explicit semantic compatibility; no paid service required for core tests.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Run local containerized services where feasible; test TLS rejection, credential rotation, partition, pool exhaustion, tenant isolation, duplicate queue delivery and same app digest across profiles.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Enterprise profile composed and signed; actual integration evidence; unchanged host digest for provider additions.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No unapproved production deployment.

## Definition of done and handoff
Create `docs/evidence/PR-10.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.

Completed 7 December 2026. [Qualification and operating limits](../../docs/evidence/PR-10.md) · [Frozen native binaries](../../docs/evidence/pr-10/frozen-binaries.json) · [Post-freeze provider replacement](../../docs/evidence/pr-10/post-freeze-replacement.log)
