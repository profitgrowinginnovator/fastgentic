# PC-12 — Shared UI, SDK and protocol adapters

**Depends on:** PC-03, PC-05, PC-08, PC-09, PC-10

**Planning status:** Approved scope. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

All applications use the same JSON-defined presentation and transport contracts.

## Inspect and reuse first

JSON-render integration, webchat, SDK packages, embedded React/React Native/headless, federation, MCP/A2A gateway; existing protocol libraries and typed surface.

## Implementation scope

- Carry forward RD-10 REST and protocol conformance and record iOS and Android qualification separately. Retain the SDK contracts needed by the later authoring programme.
- Define shared renderer schema for chat, forms, task inbox, tables, charts, document review, signatures, error/status and event/stream updates; version negotiated, accessible UI and validated actions. Data/actions come from authorized capabilities, not arbitrary code, raw HTML or arbitrary endpoint routes. Reuse Vercel JSON-render supported components and SDK packaging.
- Unify headless, browser, React and React Native client contracts with token handling, streaming, reconnection, typed errors, pagination and version negotiation. Keep thin generic wrappers; test native compatibility honestly. Reuse qualified official MCP Rust SDK (rmcp) and maintained A2A SDK/contract; preserve federation roles/trust and independently authorized remote messages, idempotent effect receipts and protocol conformance.
- Provide generic webhook/API interaction via declared operations; correlate audit and events; preserve existing proof of multi-role receiver supervision.

## Acceptance criteria (all applicable mandatory)

- [ ] Same built renderer and SDK support unrelated applications by JSON declarations; screenshots and real interactions of generic task, data table, chart and document review; keyboard/focus and error semantics verified.
- [ ] Real headless/React/React Native applicable target build/integration; protocol interoperability against separate instances using MCP/A2A and documented supported versions, including reconnect and unauthorized action.
- [ ] Invalid renderer/action schema rejected; no app-specific browser bundle, direct record bypass, script execution or cross-tenant action. UI changes activated without native/frontend rebuild.
- [ ] Federation resumes after restart with correlated receipts and bounded retries; verify platform/SDK compatibility matrix.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Retire per-example UI components, route trees, SDK shims and duplicate protocol servers only after shared UI parity. Keep generic SDK sample source and external protocol fixtures as independent tests.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-12.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
