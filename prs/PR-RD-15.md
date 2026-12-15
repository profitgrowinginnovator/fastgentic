# PR-RD-15: Generic execution explorer, cloud, security and performance

**Status:** Proposed implementation brief. **Dependencies:** RD-6, RD-10, RD-11, RD-12, RD-13, RD-14.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

examples/explorer, SDK inspector components, GCP deployment, security, CI, architecture boundaries.

## Implementation

Turn explorer into a reusable privileged operator workspace with signed read-only queries, execution graph/timeline/artifact/metrics/protocol components and scoped generic control actions; keep strict operator separation, no raw checkpoints/prompts/secret data, no arbitrary PIDs/commands. Replace bespoke explorer adapter/subprocess path with persistent authorised gateway projection. Demonstrate private GCP deployment of runtime once, then application-only activation, rollback and independent execution resume via external scheduler. Use real production-like TLS, secrets, PostgreSQL, resource/spend bounds and authenticated ingress; obtain explicit approval before live charges. Run threat-model and adversarial tests (tenant leaks, prompt injection, XSS, malicious spec, SSRF, signature/revocation, replay, CSRF, stale actions, migration, provider failure). Measure cold/warm, compile, activation, deterministic invoke, streams, concurrency, memory, resource limits, native platforms. Preliminary targets on documented reference hardware: warm small JSON compile <=2s p95, local activation <=1s p95, warm simple deterministic invocation <=50ms p95 excluding remote effects, first UI update <=250ms p95 local, cloud app activation <=15s p95 after upload; owner review after baseline, no invented results. Record model/network latency separately. Profile before optimising, avoid weakening verification.

Qualify automated resume across multiple execution owners and tenants through
the same authenticated ingress. Preserve scoped caller credentials and the
kernel's existing ownership and tenant checks.

Qualify the RD-6 registry on live Cloud Run with a read-only Cloud Storage mount, scoped publisher and approver IAM, and cold-start convergence. Qualify application-data migration approval, including compatibility with pinned executions and rollback that preserves business data.

## Mandatory acceptance

Explorer same catalogue, operator denied to ordinary users, signed evidence download, no domain adapter; no per-invoke subprocess. Actual reproducible benchmarks report distributions, hardware, versions, workloads, failure rate and old/new comparison. Security tests pass; no unqualified production claim. Cloud paid verification only with explicit approval, otherwise record local/container and pending live gate. All visual states including error/slow/recovery and operator dashboard reviewed.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
