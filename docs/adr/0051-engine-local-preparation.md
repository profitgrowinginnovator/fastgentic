# 0051 · Reuse prepared component interfaces within a kernel

Status: accepted in PC-01 on 20 December 2026. No ABI or grant change.

## Context

Registration already verifies the original signed component and prepares
the Wasmtime linker to reject incompatible imports. The previous call
path discarded that result and rebuilt the same linker per invocation.

## Decision

Keep an InstancePre with each admitted route and historical version.
Use the verified component digest for lookup within a single Kernel.
The kernel owns one engine, fixed ABI, linker definitions and engine
configuration for its lifetime. The imports take their authority from
fresh invocation state. No captured principal, file, transport, store or
provider credentials may enter a plan. A future change that binds imports
to a provider generation must partition this cache or replace the kernel
before enabling that binding.

Check signed bytes before lookup. Admission still checks grants, transport,
file ownership and resource requirements. Activation and invocation still
check trust and enforce the original digest pins. Allocate a fresh store,
limits, fuel, cancellation context and guest instance per invocation.
A failed or speculative preparation never publishes a route.
For direct registration, carry the verified signer ID across asynchronous
preparation. Keep the immutable release and bytes private. Take the
versions, trust and routes locks in activation order, recheck revocation,
key expiry and manifest expiry after the final wait, and publish both
maps together. Root keys cannot be replaced during a kernel lifetime.
Any future key rotation API must reverify the signer key as well.

Keep at most eight plans representing at most 64 MiB of original component
bytes in an engine-local least-recently-used index. Active routes and
durable versions hold independent references. These counts do not bound
native RSS or the number of explicitly retained historical versions.
Serialize misses per engine on the blocking pool. Recheck the index after
waiting. Hits can continue during a compile. A cancelled compilation may
finish, but holds capacity until it exits and cannot publish a late plan.

Warmup is opt-in for the trusted embedding through Kernel::warm_component.
Zero requests means no warmup. One call takes one signed component with
a positive budget up to 300 seconds. It verifies and links without
instantiating the guest or performing business operations. The caller
may fail startup or choose ordinary registration on error. Readiness
requires admission even when warmup succeeds. Counters expose counts
and source sizes only.

## Deferred alternatives

No native serialized code is read or written. Existing portable signatures
do not authenticate separately generated machine code. Do not enable a
persistent compiler cache without a reviewed local provenance boundary,
compatibility key, bounded storage and corruption and rollback tests.
New processes must still compile verified portable bytes. PC-14 owns this
comparison and any pooling evaluation. No supported execution or session
is retired by this change.
