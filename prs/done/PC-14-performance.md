# PC-14 — Performance, scale and resource efficiency

**Depends on:** PC-13, PC-02

**Planning status:** Local acceptance on 22 December 2026. See [timings and limitations](../../docs/evidence/PR-PC-14.md#local-decision).

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Scope decision · 22 December 2026

The owner transferred the integrated browser and container comparison
to [PC-17](../done/PC-17-house-buying.md#mandatory-integrated-performance-qualification).
The integrated targets remain mandatory there. The remaining local checks
and all local timing thresholds remain here. The original requirements
below are retained for traceability.

## Objective

Reduce cold startup and edit/deploy overhead while keeping runtime small and isolation intact.

## Inspect and reuse first

Recorded ~235 s cold browser admission; existing Wasmtime cache/AOT, pooling/InstancePre options and limits; RD-15 performance gates.

## Implementation scope

- Reproduce the PC-00 baseline and compare PC-01 cache and warmup results using PC-02 measurements. Reuse the PR #75 harness. Address measured bottlenecks from PR-24 and verify that improvements survived integration.
- Profile compile, link, install, activation, instance admission, effect and browser-ready phases separately. Use Wasmtime supported cache/precompilation, safe artifact verification, reusable pre-instantiation/engine or pooling only where P3 async guarantees and isolation proven. Avoid per-request compilation, duplicate capability instantiation and unnecessary idle services; bounded memory/concurrency, async backpressure, graceful cancellation.
- Baseline on declared reference machine and container; no network/model latency in deterministic microbenchmarks, report external latency separately. Measure cold (empty caches), warm admission, JSON edit->healthy app, p50/p95/p99, CPU, memory RSS, binary/image size, cache size and throughput. Include 1/10/100 concurrent operations with documented limits and workload, and mixed tenants/long waits.
- Approved targets on the PC-00 reference machine: cold first usable local deterministic app <=30 s and >=5x faster than reproduced comparable baseline if baseline >=150 s; warm admission p95 <=250 ms; small JSON cached edit to healthy activation p95 <=5 s; warm deterministic flow p95 <=100 ms excluding external work. Report each miss and keep acceptance open until resolved. Preserve all security guarantees.

## Original acceptance criteria

The scope decision above and linked evidence record the local disposition and the remaining integrated qualification.

- [ ] Meet all four performance targets above with comparable before and after samples.
- [ ] Reproducible benchmark harness with >=30 warm observations per case and >=5 cold trials, raw samples, cache policy/hardware, exact artifact SHA, confidence/variance and before/after. Report all targets and explicit blockers; no hidden prewarming in cold result.
- [ ] Measure repeated activation, 1/10/100 load, long-running waits, memory retention and saturation; no unbounded growth or cross-tenant data reuse. Test eviction, cache corruption/rejection, cancellation and clean fallback.
- [ ] No direct native application execution or unsigned cache trust; exact-head security/recovery regression passes. Independent review reproduces representative metrics.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Remove obsolete duplicate compilation/preparation paths only after measured equivalence; no speculative rewrite to achieve timing claims.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-14.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
