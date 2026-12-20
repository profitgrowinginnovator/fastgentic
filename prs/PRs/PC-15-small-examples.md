# PC-15 — Migrate small, technical and embedded examples

**Depends on:** PC-11, PC-12, PC-13, PC-14

**Planning status:** Approved scope. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Prove generic baseline on every small application, technical capability fixture and SDK sample.

## Inspect and reuse first

MIGRATION-MATRIX.md; examples/demo-models, embedded-headless, embedded-react, embedded-react-native, federation, infrastructure, invoice, onboarding, parallel, scenarios, toy, templates/hello; PC-00 expanded inventory.

## Implementation scope

- Migrate invoice and onboarding to generic records, deterministic flows, Rig, human approvals, UI/events as applicable. Migrate toy and parallel to reusable JSON flow/rule operations. Bring hello template onto same CLI; convert demo-models to provider-agnostic config and model evals. Make federation use shared transport/trust definitions and generic receiver. Convert infrastructure and scenarios into normal capability declarations or classify isolated qualification fixtures; never claim a fixture is a deployable app.
- Embedded headless/React/React Native samples use shared app JSON and published generic SDK setup, no sample-only backend; preserve legitimate thin SDK demonstration code. Inventory all nested entries, variants, scripts and tests; maintain README/manifest path and executable tests per entry. Use generic sandboxed sample data and fixtures.

## Acceptance criteria (all applicable mandatory)

- [ ] Every inventoried entry either runs through clean generic CLI/SDK path with signed app digest and meaningful behavior, or has reviewed fixture-only classification, isolated test command and reason.
- [ ] Invoice: typed data, exact amount/rules and configurable agent; onboarding: event -> workflow -> human step/decision -> continuation; toy/parallel: deterministic result, parallel limits/error behavior; demo-models: actual provider/test-mode evidence; federation: multi-instance A2A; SDK samples exercise shared real gateway and task/action surface.
- [ ] No per-example app server, custom webchat or launch profile. Existing documented happy/negative behaviors re-run; compare before/after and update links. Node/native build dependencies only for SDK build/test, not default backend.
- [ ] Independent reviewer installs supported entries in clean environments; report unavailable mobile devices/live provider explicitly and retain gates until qualified.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Move fixture-only source outside active examples if needed; delete equivalent bespoke app runtime/glue, not valid SDK sample or qualification code. Record per-entry deletions and supported migration.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-15.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
