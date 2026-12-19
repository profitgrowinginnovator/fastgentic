# Supervised loopback protocol receiver

Proposed for independent review. This is a local demo capability.

## Boundary

A protocol-receiver service names an installation-relative profile,
identity, signed adapter route and contract. The supervisor assigns its
loopback port, takes an exclusive service lease and loads one ResidentHost.
The signed adapter retains socket ownership, transport authentication,
request validation, delegation and invocation. The native worker handles
no payload, key, signature or business decision. It has no domain routes.
The example profiles use a private workspace/receiver with a private
listener directory for the native worker lock. No guest has that mount.

The guest accepts an optional supervision window in milliseconds. It
requires protocol:supervise as well as the exact tcp:listen grant.
An initial 250 ms window confirms a successful bind before the supervisor
announces readiness. Subsequent 3 s windows admit at most one connection.
Without this option the previous single-connection contract is preserved.
No WIT change is required. The deployed adapter must be updated and signed
before enabling this option. A previous adapter fails closed on the new
input. An early design using a writable readiness mount failed the kernel
application check. This proposal keeps that check intact.

## Recovery and tradeoffs

Each admission has a new journal identity. Idle windows also create
journal records. The loop continues only after a completed invocation.
A failure stops the worker. Ctrl-C allows the current invocation to drain,
subject to the outer supervisor's shutdown limit. After an unclean exit,
inspect the receiver inbox and execution record before reconciling any
uncertain delivery. The supervisor never resubmits a payload. The
application must define its own deduplication and acknowledgement rules.

This design leaves a short interval between closing and rebinding the
socket. Readiness indicates successful initialisation, not an uninterrupted
socket reservation. Clients may retry a refused connection before sending
bytes. They must not infer a failed effect from a missing response.
Before release, measure idle journal growth and the rebind interval,
test the actual sender across these boundaries and verify migration of
retained sessions. An always-bound listener with independent execution
identities would require an additional reviewed transport capability.
