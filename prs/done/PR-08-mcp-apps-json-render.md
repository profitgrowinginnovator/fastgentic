# PR-08 — MCP, MCP Apps and JSON-render

## Objective and prerequisite
Deliver the mcp, mcp apps and json-render milestone of Fastgentic v4. Prerequisite: PR-07. Read AGENTS.md, ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md from the original architecture pack. Verify predecessor evidence before proceeding; stop on unresolved blocking dependencies.

## Implementation requirements
Implement MCP server/client, tool/resource discovery, authenticated calls, MCP Apps resources, approved JSON-render catalogue, action validation, text fallback and HTTP/SSE streaming.

Inspect existing workspace first. Reuse working code and contracts. Add only the crates, WIT worlds, schemas and fixtures needed for this vertical slice; document exact paths and interface changes in the evidence report. Use pinned dependencies and synthetic fixtures.

## Architectural constraints
No arbitrary generated JavaScript; client support negotiated; no hardcoded named-assistant assumptions.
Preserve the five abstractions, WASI P3 target, generic kernel and signed application/infrastructure artifact model. Record deviations as ADRs for review.

## Test plan
Protocol conformance, tool schemas, disconnect/cancel, action replay, stale revision, unauthorized action, text-only client and real compatible UI client where available.
Run formatting, clippy, relevant unit/integration tests and applicable security checks. Record exact commands, versions, exit codes, artifact digests and skipped tests. Mocks do not satisfy real integration gates.

## Acceptance criteria
- Same invoice capability works via structured API, text and interactive UI; client matrix distinguishes verified and untested.
- Relevant prior milestone regression tests pass or failures are explicitly classified and reviewed.
- No unrelated changes, secrets or unapproved external deployments.

## Out of scope
No promise of full document editing inside all assistants.

## Definition of done and handoff
Create `docs/evidence/PR-08.md` containing changed files, implementation decisions, reproducible commands, actual test results, security review, measurements where applicable, blockers, rollback implications and next milestone recommendation. Update relevant documentation and ADRs. Do not mark a blocked gate complete. Stop for review before proceeding; do not merge without approval.
