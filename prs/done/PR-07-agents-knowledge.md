# PR-07 — Agents and knowledge RAG

## Objective and prerequisite
Deliver the agents and knowledge rag milestone of Fastgentic v4. Prerequisite: PR-06. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Register agent and knowledge kinds; integrate real local model, structured output validation, tool selection, budgets, hybrid retrieval, ingestion, ACL filtering, citations and recorded model effects. Extend invoice app.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
Untrusted retrieved content cannot grant permissions; model output never directly authorizes side effects; no customer data.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Run synthetic eval dataset; measure quality, latency and tokens; test injection, forbidden tools, malformed outputs, budget exhaustion, document deletion and ACL isolation.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- One application contains flows, agents, RAG and SoR; real model and retrieval evidence; thresholds justified by baseline.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No training platform or unsupported model claims.

## Definition of done and handoff
Create `docs/evidence/PR-07.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.

## Gate status, 2026-12-06

Passed the signed integration, model-effect replay and both recommendation gates. The original set caught nine of nine required reviews and the holdout caught seven of seven. Each group had two unnecessary referrals and all seven malformed cases were rejected before inference. The report retains the earlier failed measurements and the remaining limits on finding accuracy. [Execution evidence](../../docs/evidence/PR-07.md) · [Case-level evaluation](../../docs/evidence/PR-07-evaluation.md)
