# PC-15 — Migrate small, technical and embedded examples

**Depends on:** PC-11, PC-12, PC-13, PC-14

**Planning status:** Accepted locally on 24 December 2026. [Local evidence](../../docs/evidence/PR-PC-15.md) and [entry checks](../../docs/evidence/pc15/entries.md) recorded.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Prove the generic baseline on every small application, technical capability fixture and SDK sample. Migrate legacy SQL in the retained examples and trace every shared caller to its owner.

## Inspect and reuse first

MIGRATION-MATRIX.md; examples/demo-models, embedded-headless, embedded-react, embedded-react-native, federation, infrastructure, invoice, onboarding, parallel, scenarios, toy, templates/hello; PC-00 expanded inventory.

## Implementation scope

- Migrate invoice and onboarding to generic records, deterministic flows, Rig, human approvals, UI/events as applicable. Migrate toy and parallel to reusable JSON flow/rule operations. Bring hello template onto same CLI; convert demo-models to provider-agnostic config and model evals. Make federation use shared transport/trust definitions and generic receiver. Convert infrastructure and scenarios into normal capability declarations or classify isolated qualification fixtures; never claim a fixture is a deployable app.
- Embedded headless/React/React Native samples use shared app JSON and published generic SDK setup, no sample-only backend; preserve legitimate thin SDK demonstration code. Inventory all nested entries, variants, scripts and tests; maintain README/manifest path and executable tests per entry. Use generic sandboxed sample data and fixtures.

## Review desk redesign

On 22 December 2026 the owner approved the [review desk redesign](../../docs/prototypes/pc15/README.md) at `6133f58` for implementation in PC-15. The decision covers desktop and mobile, both themes, row navigation, inline actions and evidence fields, independent pagination, the ribbon emblem and the shared sign-in experience.

Use the same signed presentation catalogue and shared Fastgentic webchat for invoice and customer onboarding. Remove duplicate case navigation. Keep provider-managed SSO separate from local development invitations. Check keyboard access, denial, recovery, stale tasks and cross-tenant isolation. The signed practice cases are design evidence. Production migration still requires durable live data, parity, recovery evidence and final human review. PC-13 and PC-14 acceptance remain prerequisites for PC-15 acceptance.

## Legacy SQL migration transferred from PC-07

On 20 December 2026 the owner assigned all legacy SQL conversion and retirement to PC-15. Start with the [PC-07 rehearsals](../../docs/evidence/PR-PC-07.md) and [file ledger](../../docs/evidence/pc07/legacy.tsv). Refresh the inventory against current sources, including invoice, network, embedded React, setup scripts, packaging and dynamically installed statements. Trace each candidate to its callers. Record the reason and reviewer for any fixture-only classification or unrelated match.

On 22 December 2026 the owner reassigned the domain conversions with
their callers and all parity, migration, recovery and retirement checks.
[PC-16](../done/PC-16-network-travel.md#mandatory-legacy-conversion) owns the 20
travel and one network SQL files. [PC-17](../done/PC-17-house-buying.md#mandatory-legacy-conversion)
owns 140 home-buying SQL files. PC-15 retains the five invoice files,
the embedded React seed and shared caller discovery. The conversion of
a domain-specific path in a shared caller follows the owning domain.
Keep current application versions pinned until parity and recovery pass.

## Acceptance criteria (all applicable mandatory)

- [x] Account for all 167 standalone SQL files, 133 potential embedded SQL or setup callers and newly discovered paths. For the retained examples, convert every preinstalled example-specific statement, inline query and schema driver to shared record plans or reusable platform capabilities. Link evidence for each disposition.
- [x] Test applicable access checks, tenant isolation, explicit historical owner mappings, uniqueness and atomic status audit. The domain-specific shared sale and travel checks follow their respective conversions. Verify denied and conflicting writes leave records and events unchanged.
- [x] Rehearse backup, read-only export, scoped import, replay and rollback. Compare rows, references and event history, verify pinned sessions resume, and retire superseded paths only after parity and data preservation are demonstrated.

- [x] Every inventoried entry either runs through clean generic CLI/SDK path with signed app digest and meaningful behavior, or has reviewed fixture-only classification, isolated test command and reason.
- [x] Invoice: typed data, exact amount/rules and configurable agent; onboarding: event -> workflow -> human step/decision -> continuation; toy/parallel: deterministic result, parallel limits/error behavior; demo-models: actual provider/test-mode evidence; federation: multi-instance A2A; SDK samples exercise shared real gateway and task/action surface.
- [x] No per-example app server, custom webchat or launch profile. Existing documented happy/negative behaviors re-run; compare before/after and update links. Node/native build dependencies only for SDK build/test, not default backend.
- [x] Independent reviewer installs supported entries in clean environments; report unavailable mobile devices/live provider explicitly and retain gates until qualified.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Move fixture-only source outside active examples if needed; delete equivalent bespoke app runtime/glue, not valid SDK sample or qualification code. Record per-entry deletions and supported migration.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-15.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
