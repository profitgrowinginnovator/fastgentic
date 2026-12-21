# PR-23 — Prepared interfaces, warmup and fast instantiation

## Outcome

Reduce repeated host and WASI import setup, linking and component instantiation without sharing per-request guest state, permissions or tenant context. Use PR-21 profiling and PR-22 cache where available. Reuse the ideas of Greentic's prepared `InstancePre`, adapted to Fastgentic's actual Wasmtime 51 async component/WASI p3 APIs.

## Work

- Trace which engines, linkers, host imports, component export indices, stores and instances Fastgentic currently creates per process, route and invocation. Profile before changes and record findings.
- Reuse an engine and pre-register reusable host/WASI interfaces where compatible with current configuration. Cache `InstancePre` or the appropriate pre-instantiation bindings and resolved export indices by verified component identity, engine/config, interface/ABI version, provider bindings and any capability/policy or generation fields affecting linkage. Rebuild when an applicable dependency or authorization boundary changes. Do not reuse resolved imports that capture tenant-specific authority across tenants.
- Each invocation gets correctly scoped state, principal, resource accounting, deadlines, cancellation and a fresh or demonstrably safely reset `Store`/guest instance. Do not pool live state across tenants or requests unless reset and isolation are proved; prefer fresh stores. Recheck authorization, release trust, expiry and revocation at required boundaries; cached code is not a cached permission grant.
- Provide configurable bounded startup warmup of configured signed app and infrastructure components, interface registration and safe link preparation. Define readiness semantics, strict/best-effort modes, timeout, bounded concurrency, resource/memory limits, failures and zero-prewarm behavior. Do not execute arbitrary side-effecting guest operations to warm them; optional explicit safe no-op probes must be sandboxed and documented. Ensure guest startup cannot perform an unintended booking or other side effect.
- Evaluate pooling allocator and copy-on-write only if compatible with component-model async, platform support and existing memory/table limits. Enable only where benchmarks and isolation tests support it; expose resource ceilings and backpressure. Never lower security or loosen limits just to hit a latency target.
- Instrument engine creation, linker construction, prepared lookup, store/instance creation, invocation and teardown. Quantify overhead, cache hits, misses, invalidation, ready time and memory/residency. Explain lifecycle and deployment choices.

## Verification and acceptance

- Show measured before/after p50/p95/p99 for cold process, prewarmed ready, first invocation after ready and repeated invocations on the real signed app plus infra. Include configuration, resource/memory costs and separate external service time; millisecond results are measurements, not assertions.
- Tests prove linker/prepare work is reused when expected, and not reused with mismatched runtime, interface, provider or policy generation. Concurrent multi-tenant tests verify isolation of principal, scoped imports, guest state, memory and secrets, and revalidation on revoke/expiry.
- Verify cancellation, reentrant dispatch, resource limits, concurrent requests, restart/resume and fault paths. Confirm warmup has no real external side effects and readiness reports partial failures honestly. Demonstrate bounded behavior at saturation and run relevant regressions.
