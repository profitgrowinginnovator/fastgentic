# PR-09 — Human work extensibility proof

## Objective and prerequisite
Deliver the human work extensibility proof milestone of Fastgentic v4. Prerequisite: PR-08. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Freeze host/compiler digests; register human kind; compose workforce and collaboration providers; implement skills-based offers, atomic claim, drafts, reassignment, escalation, delegation, peer review and typed completion. Build conveyancing workspace and real tracked-change DOCX integration.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
Human substates outside kernel; authenticated attestation bound to document digest; reauthorize every action; use synthetic contracts and check editor licensing.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
AI analysis -> human claim -> host kill -> resume -> AI research delegation -> real DOCX tracked changes -> peer review -> parent completion; test conflicting claims, revoked access, stale artifact, fake attestation, duplicate events and provider swap.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Unchanged host/compiler and existing app digests; real redline verified in OOXML and editor; compatible workforce provider replacement without app rebuild.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No marketplace payments or bespoke Word clone.

## Definition of done and handoff
Create `docs/evidence/PR-09.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
