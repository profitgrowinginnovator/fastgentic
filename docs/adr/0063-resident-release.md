# 0063 · Bind a verified release to the resident component

Proposed for PC-14. Extends ADR 0051. No ABI or portable format changes.

A local profile of repeated signed invocations showed digest calculation
inside repeated execution store calls. A resident entry executes its
immutable Wasmtime plan. It never executes the original byte vector
again. Retaining that vector solely to hash it on each dispatch costs
time and memory for each retained version.

Verify each new source in full before preparation or plan reuse. Only
the artifact module can construct a VerifiedRelease from those bytes,
their signed release and current trust. The preparation path binds the
verified digest to the same component or its engine-local plan. Keep the
release and digest private alongside the plan and discard the redundant
source reference after preparation. Never serialize this binding, accept
it from disk or share it through the preparation cache.

Each existing revalidation site still verifies the exact signed metadata
with current roots and checks the digest against the admitted identity.
Expiry, revocation, route and tenant authorization, grant checks, historic
pins, invocation isolation and resource limits remain in force. The plan
and release must stay immutable and be replaced as one entry. A future
mutable plan API would invalidate this decision. An engine restart or
admission of another file always requires full source verification.

Rollback restores source retention and hashing in the resident process.
No execution data conversion is required.
