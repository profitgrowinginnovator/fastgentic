# PC-19 — Shared Operations Centre and Explorer migration

**Depends on:** PC-02, PC-03, PC-05, PC-12, PC-13, PC-14

**Planning status:** Approved scope. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Make Explorer a generic administration and operational experience, not a separate runtime.

## Inspect and reuse first

examples/explorer, existing legacy prepared worker runtime, release/admin controls, existing evidence and RD-15.

## Implementation scope

- Reuse shared renderer and authorized admin/query capabilities for applications/digests, health, workers, executions, events/retries/DLQ, human queues/SLA, agent metrics/evals, retrieval/index status, logs/audit, policy and capability diagnostics. Expose real durable data, filtered by tenant and permissions, bounded paging and time ranges. Configuration/deployment actions are authenticated, authorized and audited; distinguish local development and production operators.
- Replace Explorer's legacy worker backend with generic install, gateway and declared app/manifest for example browsing; no unsafe automatic launch or separate per-demo executor. Use existing health endpoints and optional OTLP destination, no mandatory Grafana or separate monitoring server. Show redacted errors, correlation IDs and clear unavailable state.
- Support safe operator retry/resume/inspection under documented effect certainty; no blind replay or changing persisted pins.

## Acceptance criteria (all applicable mandatory)

- [ ] Inspect a real migrated workflow end-to-end, correlate events, traces, human tasks, effect and policy decisions; queue backlog/DLQ/oldest age, compile timing, worker health and eval reports reflect actual runtime state.
- [ ] Approved operator actions tested on disposable profiles; cross-tenant/unauthorized actions and secret leaks denied, denied attempts audited, uncertain external writes not replayed automatically.
- [ ] Explorer launches clean generic JSON applications using common lifecycle; normal app UI unaffected. Existing explorer scenarios qualified or explicitly classified, no legacy prepared backend dependency.
- [ ] UI screenshots, accessibility/error state, load/pagination and exported telemetry measurements captured; optional monitoring outage doesn't block business execution.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Remove Explorer legacy executor, bespoke route/backend and duplicate UI after parity; keep generic operator surface, protected administrative operations and prior evidence.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-19.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
