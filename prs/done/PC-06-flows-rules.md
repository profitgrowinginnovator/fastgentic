# PC-06 — Deterministic flows and reusable rules/math

**Depends on:** PC-01, PC-02

**Planning status:** Accepted locally on 20 December 2026. [Local evidence](../../docs/evidence/PR-PC-06.md) at `ee9d5756ef0d7c0327b70fcf1945af9dadaf84682353ca83b8c382136362d9e2`. Hosted release checks remain separate.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Build generic typed, replayable flow operations with established expression and decimal libraries.

## Inspect and reuse first

Existing DAG/flow/compiler, condition parser, effect ledger and registry; CEL family qualification, rust_decimal, schemas.

## Implementation scope

- Define versioned typed expression contract and bounded pure evaluators for predicates, transformations, validations, computations and rule decisions. CEL for safe expression subset if qualified; decimal and explicit currency rounding at financial boundaries rather than float. Separate pure operations from external effects. Provide generic loops/branches/fan-out/join with limits, timers, event waits and structured errors using existing contracts.
- Use JSON declarations for input/output type checking, references, expressions, operations, retries, deadlines and compensating actions; validate missing fields and malformed graphs before signing. Persist checkpoints and execution digest; deterministic clock/ID inputs supplied explicitly; no hidden external action in evaluator. Enforce resources and emit audit/metrics.
- Publish reusable rules/decision tables and examples of tax, discount, dates and constraints with no CPQ-specific hardcoding.

## Acceptance criteria (all applicable mandatory)

- [x] Golden replay of same input and explicit time/config yields identical normalized outputs/effect plans and recorded version; tests for old/new digests across waits and restart.
- [x] Expression type mismatch, unknown variable, divide-by-zero, overflow, over-limit loops and invalid graph fail with typed errors.
- [x] Financial vector tests for decimal scale, half-even or explicitly declared rounding, bundled/tier amounts and tax; no binary floats in exact pricing. Effect retries preserve idempotency and uncertainty disposition.
- [x] Define/modify/test a flow purely with JSON, same host/renderer binary; compare performance versus existing rules.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Replace bespoke expression/rules logic after compatibility vectors pass; no second flow engine or domain-specific 'calculate quote' primitive.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-06.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
