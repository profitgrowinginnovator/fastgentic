# PC-19 — Shared Operations Centre and Explorer migration

**Depends on:** PC-02, PC-03, PC-05, PC-12, PC-13, PC-14, PC-15.5

**Planning status:** Approved scope. Acceptance pending.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## PC-15.5 compatibility

Recheck [shared capability tests](../PC-15.5-CAPABILITIES.md) A, C, E, F and J against the installed runtime and the domain journeys below. Include operator diagnostics from J for the workflows under test.

Apply [PC-15.5](../done/PC-15.5-self-describing-applications.md) to every supported variant. Test local and GitHub sources, generated templates, interactive and unattended settings, validation without mutation and recovery from invalid upgrades. Record exact digests and results in this milestone’s evidence.

- [ ] Convert Explorer and the Operations Centre to the common descriptor and installed lifecycle. Discover allowed local and GitHub applications through verified descriptions. Browsing and generating a template must never launch an app, apply migrations or request its secret values.
- [ ] Render mandatory, optional, conditional and unresolved settings from the same schema as the CLI. Show safe status, version, digest and compatibility diagnostics only to authorized operators. Require separate audited grants for prepare, activation, secret binding and rollback. Never return raw secrets to the browser.
- [ ] Exercise read-only and privileged profiles, an optional OTLP outage, malicious descriptors, revoked access and tenant boundaries. Verify unauthorized launch leaves no state. Upgrade Explorer independently and inspect a migrated workflow without changing its pins or replaying effects.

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
