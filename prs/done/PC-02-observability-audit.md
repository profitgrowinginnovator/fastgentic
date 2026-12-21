# PC-02 — Tracing, logs, metrics and immutable audit evidence

**Depends on:** PC-00, PC-01

**Planning status:** Accepted locally on 20 December 2026. [Local qualification](../../docs/evidence/PR-PC-02.md) at `53af6a1c7494105e9aaac45826f2df4c56b4f16db0c071e66030d924e833e301`. Owner approved prototype and working design. Live PostgreSQL, external OTLP and release qualification remain open.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Make operational observability and business audit platform capabilities shared by all applications.

## Inspect and reuse first

Existing execution/effect journal, host/gateway logs, secret redaction, review and supervisor events; tracing, tracing-subscriber/appender, OpenTelemetry, rig-otel; evaluate signed audit checkpoints.

## Implementation scope

- Instrument compilation, cache hits, misses, fallback, warmup and admission separately. Compare instrumented and uninstrumented costs using PC-00 workloads. Send measured bottlenecks to the owning brief as they emerge.
- Standardise structured tracing spans for request, tenant, app/digest, execution, flow step, provider, agent invocation, event, human decision and effect receipt. Propagate correlation across asynchronous resume and protocol boundaries; redact payloads and secrets by default; enable sampling only for diagnostics, never required audit.
- Use embedded tracing and bounded exporters; optional OTLP and metrics endpoint with documented cardinality and resource limits. Capture token use/cost where reported, queue age/retry/DLQ, worker/flow latency, RAG, HTTP, compile, activation and resource metrics. No mandatory dashboard backend.
- Extend existing durable audit journal with actor/subject, delegated origin, decision, target, before/after digest, policy version, outcome, correlation, timestamp and immutable execution pin. Restrict reads and exports by tenant and role, record retention and purge semantics. Evaluate signed checkpoints/export manifests and external retention; do not claim tamper-proof without external anchors.

## Acceptance criteria (all applicable mandatory)

- [x] A real workflow across agent, human and deterministic step can be followed end-to-end via one correlation ID in logs, optional exported traces and durable audit query.
- [x] Test failure, denial, replay, restart, redelivery, exporter outage and log disk/resource limits; business operations and audit durability remain correct.
- [x] Secret/PII fixtures do not appear in logs/metrics/traces; cross-tenant audience cannot read audit. Audit authorization, actor attribution, checkpoint verification/alteration detection and retention tested separately.
- [x] Publish actual metrics example and a bounded local operations view; disabled external exporter incurs measurable overhead budget versus baseline.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Replace scattered ad-hoc logging and example-specific audit stores with shared APIs once parity verified. Preserve historic records and distinguish diagnostic logs from business audit.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-02.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
