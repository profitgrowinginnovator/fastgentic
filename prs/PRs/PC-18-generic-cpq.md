# PC-18 — Generic Configure Price Quote and order example

**Depends on:** PC-11, PC-12, PC-13, PC-14, PC-15, PC-15.5

**Planning status:** Approved scope. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## PC-15.5 compatibility

Recheck [shared capability tests](../PC-15.5-CAPABILITIES.md) A through I against the installed runtime and the domain journeys below. Include operator diagnostics from J for the workflows under test.

Apply [PC-15.5](../done/PC-15.5-self-describing-applications.md) to every supported variant. Test local and GitHub sources, generated templates, interactive and unattended settings, validation without mutation and recovery from invalid upgrades. Record exact digests and results in this milestone’s evidence.

- [ ] Use one signed CPQ application for cloud/AI, telecom, banking and nonclinical healthcare. Each profile selects authenticated catalogue, currency, price book, policy and capacity data through declared bindings. Keep business calculations in the application. Prove dataset-only changes preserve the application digest.
- [ ] Discover Rig, knowledge and fulfillment requirements from selected WASM providers. Simulated orders require no live fulfillment credentials. Test missing data, expired secret references, unauthorized tenant overrides and conflicting profile settings before any reservation.
- [ ] Prepare, validate and run all four profiles with the same installed CLI and renderer. Upgrade a catalogue independently and preserve issued quotes, pending approvals and idempotent order receipts on rollback.

## Objective

Prove a complex multi-industry business application is expressible with one generic definition and the existing platform.

## Inspect and reuse first

CPQ-CONFORMANCE.md; generic SoR/flows/agent/tasks/knowledge/events/authorization; no previous hard-coded CPQ engine; use synthetic MEEZA-like commercial dataset, no proprietary real catalogue needed.

## Implementation scope

- Define one JSON application with organisation-specific catalogue and policy data, reusable SoR schemas, rule tables, deterministic calculation flows, event-driven approvals, Rig-based assistant, human tasks and shared JSON-render views. Seed four independent profiles (cloud/AI, telecom, banking business service packages, private healthcare nonclinical service packages). Same logical app/digest for compatible dataset-only variants; tenant rules in records or explicit configuration not distinct code.
- Implement full catalogue -> config constraints -> pricing -> solution/draft quote -> approve -> issue immutable quote -> acceptance/order -> capacity reservation/confirmation -> reporting. See CPQ-CONFORMANCE.md for required schema, calculation semantics, events, fixtures and test vectors. Use generic decimal/CEL/transactions, no CPQ-specific host primitive. Agent gathers requirements, recommends options with sources, calls deterministic capability and explains result; never invents price/stock/tax or approves itself.
- Allow pricing and questionnaire edits in data/JSON without native rebuild, effective date price book/version resolution and approval based on exact quote digest. Human decisions, permission and transactional idempotency; realistic synthetic documents and capacity. Order fulfillment is simulated/external adapter contract, not actual billing or financial/clinical decision.

## Acceptance criteria (all applicable mandatory)

- [ ] Run entire CPQ-CONFORMANCE.md matrix on four datasets, with at least one successfully issued and accepted order per industry, independently calculated golden amounts, and negative cases. Same signed application digest/host/renderer for dataset-only profiles, hashes captured; no four application code forks.
- [ ] Quote version immutable after issue; revision creates new version and invalidates old approval where relevant. Stale/expired/rejected quote and capacity contention cannot create invalid order; duplicate event/order does not double reserve.
- [ ] Agent must retrieve current catalogue/rules, exact deterministic price tool result and citations. Agent refuses unauthorized actions, unsupported configuration, unavailable capacity or ambiguous price book; user sees explicit escalation. Deterministic test assertions 100% pass; live evaluations explicitly distinguish unavailable provider.
- [ ] Use events to initiate quote, request approval, issue and accept; real durable audit/effect receipts and human decisions; dashboards/report rows separated by currency. Change a rule, approval and displayed field without recompiling host or frontend; report benchmarks and eval results.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

No app-specific Rust/JS/SQL, no new generic-looking CPQ engine. Only app JSON, seed, knowledge files and ordinary conformance fixtures allowed; upstream generic gaps addressed in owning platform brief, not forked here.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-18.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
