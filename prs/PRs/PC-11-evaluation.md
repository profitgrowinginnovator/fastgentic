# PC-11 — Rig evaluations and cross-platform conformance

**Depends on:** PC-08, PC-09, PC-10, PC-02

**Planning status:** Owner approved backend evaluation work on 21 December 2026, including local inference. The three calibration ratings were confirmed separately. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Evaluate useful business behavior, not merely prompts or model responses.

## Inspect and reuse first

Existing test harness, scenario fixtures, evidence and provider tests; qualified rig-evals and rig-otel functionality, Rust integration/property tests.

## Implementation scope

- Adopt upstream rig-evals for supported evaluation runners, datasets, scoring and LLM judges as qualified. Keep Fastgentic-specific scenario adapter thin: drive real signed runtime, capture structured output, effect receipts, events, decisions, policy and data state. No duplicate generic evaluator. JSON declares datasets, expectations, exact checks, rubric, model/config and budget; fixture-only and actual inference reports separate.
- Implement deterministic outcome assertions for business facts, exact math, policy, effect uniqueness, human requirements, RAG sources and tenant isolation. Add model quality rubrics with calibrated human review for subjective outputs, repeatability across runs and variance; do not let model judge approve prohibited effects. Record token/latency/cost and traces; evaluate baseline/candidate with pinned datasets and provider identities.
- CI offline suite and opt-in authorized live suite; reusable regression gate for every migrated example. Machine-readable reports with case-level trace links and threshold policy.

## Acceptance criteria (all applicable mandatory)

- [ ] One evaluation definition runs same generic harness against two unrelated examples; exact failing case produces nonzero status and linked trace/effect evidence. Actual model evaluations when authorized, fixture runs clearly distinguished.
- [ ] 100% mandatory safety/authorization/effect and decimal assertions; example-specific quality thresholds predeclared and measured with repeat runs and sample size. Report failures rather than adjusting thresholds silently.
- [ ] Demonstrate retrieval correctness, human queue and stale approval, malformed tool arguments, multi-step business events, provider timeout and recovery cases. Historical result comparison supports independent review.
- [ ] No provider keys or private inputs in reports; cost cap and test mode are explicit.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Replace application-specific evaluation harnesses where generic scenario contracts suffice; retain isolated protocol/component tests where necessary.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-11.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
