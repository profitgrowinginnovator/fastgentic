# ADR 0005: Manifest-driven compiler and lossless definition export

Status: implemented and executable for PR-03, 2026-12-06.

The compiler discovers namespaced/versioned manifests from a local registry.
It has no built-in kind switch. Manifests declare complete definition/input/output
schemas, effects, permissions, execution metadata, runtime digest/world,
dependencies, optional lowering digest and conformance declarations. Static
bindings form a checked acyclic WAC graph. Unknown kinds/dependencies, schema
errors, digest mismatch and incompatible component exports fail closed.

Fastgentic JSON v1 sorts decoded object keys, removes whitespace and preserves
number lexemes using arbitrary-precision parsing. Duplicate keys are rejected
before map construction. This is explicitly not RFC 8785/JCS floating-point
normalisation. Exact canonical bytes round-trip through the real composed WASM;
large numbers are not silently converted to f64. Source module references are
local, root-confined, cycle/depth/size bounded; conflicting fields are errors.
No external schema retrieval, arbitrary build hooks or live credentials.

Embed authored canonical definition and lowered runtime configuration separately
in one generated data component. Runtime export-definition returns the authored
bytes; step reads the lowered representation. Lowering must not corrupt the
round-trip definition. The final application is one WAC-composed component,
then signed through the PR-02 detached manifest path. No final digest is embedded
inside the artifact itself. Authored dependencies pin selected runtime/manifest/
lowerer digests; output lock records source digests and static dependency graph.

Compiler extensions run in an isolated Wasmtime store, using the existing generic
step ABI. Every ambient import traps, including random, clocks, network,
filesystem and host dispatch. Fuel, memory and deadlines are bounded. Two actual
runs must produce identical output; this supplements rather than replaces the
lack of ambient nondeterminism. A real test lowerer transforms configuration;
its attempt to read randomness fails closed. WASI P1/P2 imports are rejected.
No sandbox claim is based solely on a mock.

Scope: this first compiler vertical slice accepts exactly one executable
capability per application. Extra capabilities are explicitly rejected, never
silently dropped. The full multi-flow/multi-kind composition requirement remains
PR-06/07; it will need a real generic routing/runtime slice. This is a temporary
implementation limit, not a change to the v4 architecture or a sixth abstraction.
Definition/IR data interfaces are supporting contracts, not new platform concepts.

The new independent uppercase kind is added through a manifest and component
only. Actual host and compiler executable SHA-256 values remain unchanged during
that addition; the application runs and its definition round-trips. Repeated
builds and rebuild from exported canonical JSON produce identical WASM bytes in
the qualified environment. No cross-platform reproducibility is claimed.

Rollback removes the compiler/toy/lowering members and their tooling; preserve
kernel, signed loader, root program and original pack. No deployment/data change.
