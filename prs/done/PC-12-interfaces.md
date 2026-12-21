# PC-12 — Shared UI, SDK, protocol adapters and scheduling

**Depends on:** PC-03, PC-05, PC-08, PC-09, PC-10

**Planning status:** Owner approved the desktop and mobile scheduling prototype on 21 December 2026. The owner also approved the working board with signed JSON creation on 21 December. Engineering review passed at [b2f9daf](../../docs/evidence/PR-PC-12.md#independent-acceptance).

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

### Scheduler schema

Define a versioned JSON Schema for signed application schedules, with a stable
schedule ID, enabled state, typed target reference, validated input bindings
and exactly one trigger. Support all four target kinds through existing
platform contracts.

- A flow starts a new execution.
- An agentic worker starts a bounded worker execution under its assigned grants.
- A business event publishes a typed event through the PC-03 durable event path.
- Human work creates a PC-09 work item under its signed policy. A timer cannot
  claim, approve or complete the task on behalf of a person.

Support one-time execution at a specific RFC 3339 date and time with an
explicit offset, and recurrence every minute, hour, day, week, month or year.
Allow a positive interval, an anchor and an IANA time zone for recurring
calendar schedules. Document and test local-time behavior across daylight
saving gaps and folds, short months and leap days. Distinguish calendar
months and years from a fixed number of seconds. Reject contradictory,
unknown or unbounded catch-up settings at validation time.

Reuse the durable timer store and scheduler. Persist the next occurrence,
occurrence identity and delivery status. Define bounded missed-run and
overlap policies, pause, resume, cancellation and schedule revision behavior.
Recheck tenant authority and target grants at dispatch. Deduplicate on
schedule identity, revision and scheduled instant within the tenant.
Preserve the selected release digest for started work. Reconcile uncertain
effects before retrying. Expose next run, last result and errors through the
shared interfaces with an audit trail. No per-app cron scripts or UI timers.

## Acceptance criteria (all applicable mandatory)

- [x] Publish the versioned scheduler schema and valid JSON examples for each target. Validate all six recurrence units and one-time dates with a controlled clock. Reject invalid targets, ambiguous dates, missing grants and cross-tenant dispatch.
- [x] Prove all four timer targets on signed releases through the same scheduler. Show a single logical dispatch across scheduler races, restart, missed ticks, pause, cancellation and JSON-only upgrades. Verify daylight saving, month-end and leap-day fixtures and that human work remains pending until an eligible reviewer acts.

- [x] Same built renderer and SDK support unrelated applications by JSON declarations; screenshots and real interactions of generic task, data table, chart and document review; keyboard/focus and error semantics verified.
- [x] Real headless/React/React Native applicable target build/integration; protocol interoperability against separate instances using MCP/A2A and documented supported versions, including reconnect and unauthorized action.
- [x] Invalid renderer/action schema rejected; no app-specific browser bundle, direct record bypass, script execution or cross-tenant action. UI changes activated without native/frontend rebuild.
- [x] Federation resumes after restart with correlated receipts and bounded retries; verify platform/SDK compatibility matrix.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Retire per-example UI components, route trees, SDK shims and duplicate protocol servers only after shared UI parity. Keep generic SDK sample source and external protocol fixtures as independent tests.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-12.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
