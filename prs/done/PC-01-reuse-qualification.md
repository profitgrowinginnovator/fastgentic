# PC-01 — Dependency qualification and WASI P3 boundaries

**Depends on:** PC-00

**Planning status:** Accepted on 20 December 2026. [Local qualification](../../docs/evidence/PR-PC-01.md) at `b99614c2c42b5a6d0b4e755a49a17307fcf180a195bb316760d85b3120b6e790`.

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

Use maintained components rather than building another framework; prove the minimum viable footprint.

## Inspect and reuse first

TECHNOLOGY-DECISIONS.md; existing catalogue/WIT, host bridges, Rig spike, lockfile, licenses, CI and compiler constraints.

## Implementation scope

- Use the signed PR #75 workload from PC-00 to implement and measure safe cache reuse and prepared interfaces early. Follow the [cache](../archived/PR-22-Native-Compilation-Cache.md) and [warmup](../archived/PR-23-Prepared-Interfaces-Warmup.md) checks. Compare empty-cache startup, fresh-process disk reuse and warm memory. Keep warmup explicit. Retain the portable signed path if isolation or compatibility is unproven.
- For each candidate create a bounded spike: Rig and rig-evals/rig-otel; async-nats/CloudEvents; Rauthy OIDC; Cedar; CEL and rust_decimal; tracing/OpenTelemetry; retrieval and optional database adapters; SDKs; Wasmtime optimisation. Document owned upstream version, license, maintenance, dependency tree, compile time, binary size and P3 compatibility.
- Compile representative component to real P3, validate boundary and async behavior; where upstream cannot run there, test narrow native provider boundary instead. Prefer stable existing host APIs and no duplicated provider clients. Document selection/rejection with rationale, costs and fallback plans. Pin versions only after evidence.

## Acceptance criteria (all applicable mandatory)

- [x] Compare cached and uncached signed results. Verify rejection of incompatible or corrupt entries, tenant isolation, revocation, bounded resources and safe fallback. Record any deferred optimisation and its PC-14 verification case.
- [x] One decision record per candidate with measured size and compatibility, including current Rig native-versus-component results, and known limitations of rig-evals and rig-otel.
- [x] Local bare-minimum deployment starts without Java/Python, identity server, broker, external telemetry or vector service; optional profile dependencies are explicit.
- [x] One actual signed component calling any approved bridge completes with durable evidence; no undisclosed P2 or native business logic fallback.
- [x] Version/license/security inventory and CI allowlist agreed; rejected libraries not pulled into default binary.

- [x] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [x] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Do not fork upstream or introduce redundant third-party implementations where existing reusable components meet contracts.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-01.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
