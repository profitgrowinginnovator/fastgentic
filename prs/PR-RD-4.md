# PR-RD-4: Persistent runtime and unified authenticated gateway

**Status:** Proposed implementation brief. **Dependencies:** RD-3.

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

crates/host, kernel, ingress, SDK serve, infrastructure adapters, identity provider.

## Implementation

Provide one stable logical endpoint for many signed apps and tenants; keep security isolation in distinct stores/processes/services when required, not one gateway per role. Use persistent Wasmtime engine and bounded instances, no subprocess per invoke or resume. Share authorisation, capability discovery, action dispatch, execution status and protocol adapters. Use existing identity contracts with OIDC/JWT or equivalent delegated identities, secure session exchange and renewal, per-request tenant/resource checks, revocation, rate limits and audit. Demo identities are explicitly synthetic and assigned server-side; no copied bearer secrets, no fake production login. Support independently authenticated firms through the same gateway without shared grants. Preserve durable checkpoints, fencing, effect reconciliation and cancellation.

## Mandatory acceptance

One stable endpoint handles two unrelated signed apps and at least two tenants/roles; independent users cannot access each other. Prove concurrent calls, streaming, wait/resume, restart recovery, revoked identity, expired token, wrong resource, replay and isolation. No process spawn on ordinary invoke; report process topology, memory, P50/P95 and bottlenecks. Same kernel boundary/digest for capability additions.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
