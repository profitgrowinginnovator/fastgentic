# PC-00 — Baseline, ownership and inventory

**Depends on:** None (start here)

**Planning status:** Accepted by independent review and owner on 20 December 2026. [Evidence and scope](../../docs/evidence/PR-PC-00.md) at candidate `a1d8a4d37dca164078f50d7851a16f0781c5296a1caa6e6e3221c4222768b09b`.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Reconcile the actual current repository with this programme without creating duplicate work.

## Inspect and reuse first

AGENTS.md and nested instructions; DESIGN/IMPLEMENTATION/ORCHESTRATION; RD-2 and RD-10–16; release/CI, Cargo.lock, current GitHub PRs and worktrees; all examples and templates.

## Implementation scope

- Reconcile every row in the [backlog map](../BACKLOG.md), including pending RD-2 reviews. Record PR #79 separately from the pinned baseline. Inspect PR #75 before writing benchmark code. Reuse its signed runtime harness where qualified and run a quiet baseline on a declared machine with the [approved PC-14 budgets](../PRs/PC-14-performance.md). Save raw samples, workload, cache state and host, renderer and application digests before optimisation.
- Record clean HEAD, releases, branch/worktree and dirty work, platform component/contract inventory and dependency/licence inventory.
- Map archived requirements to PC owners by owning files, contract versions, gates and status. Inventory every executable example, frontend, prepared profile, launcher, binary, script, fixture, docs link and generated artifact. Classify production, generic reusable, migration-only, test-only or retired.
- Establish exact-head review, nonoverlapping worktrees, evidence locations, approved command/time budget, and baseline cold/warm latency and deploy size with hardware and configuration. Identify current gaps without rebuilding existing signed components.

## Acceptance criteria (all applicable mandatory)

- [x] Record at least five cold trials and 30 warm observations per available case, with p95, raw samples and reproducible commands. Identify any unavailable benchmark or missing evidence and its owner before tuning that path.
- [x] Inventory all 15 example groups and hello template; discover any added since reviewed HEAD. Every executable entrypoint maps to a later PR or justified test-fixture exemption.
- [x] DAG has no cycles; every outstanding RD gate has an owner, acceptance criteria and dependency; no duplicate implementation tracks.
- [x] Reproduce documented baseline tests/evidence or mark unsupported/unreproduced, with exact commands and status.
- [x] Provide an owner review checkpoint before proceeding; unresolved blockers remain explicit.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

No deletions in this PR. Freeze inventory and initial deletion ledger; record version/rollback obligations.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-00.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
