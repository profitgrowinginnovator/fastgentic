# ADR 0003: Qualify native P3 with SDK 34 and aligned bindings

Status: accepted by owner’s instruction to proceed, 2026-12-06. Supersedes ADR 0002's
active toolchain blocker, retaining its failure history.

## Evidence and decision

Use the isolated macOS arm64 toolchain pinned in spikes/p3/toolchain/artifacts.json
and rust-toolchain.toml: Rust nightly 2026-12-05 (1.102.0, LLVM 23.1.7), SDK 34
(Clang/LLD 23.1.0), wit-bindgen 0.64.0, wasm-tools 1.264.0, WAC 0.12.0 and
Wasmtime 48.0.11. Use the distributed P3 std and external P3 Clang linker with
`-Clink-self-contained=n`. SDK 34 supplies actual P3 libc/startup objects.
No P1/P2 archive or adapter is substituted.

Upstream requirements consulted:
- https://doc.rust-lang.org/nightly/rustc/platform-support/wasm32-wasip3.html
- https://github.com/WebAssembly/wasi-sdk
- https://github.com/WebAssembly/wasi-sdk/releases/tag/wasi-sdk-34
- https://github.com/bytecodealliance/wasmtime
- https://github.com/bytecodealliance/wac

## Findings that affect later implementation

1. The prior missing `-lc` error was a missing sysroot, not architectural failure.
2. Old wit-bindgen 0.57.1 linked against the new P3 std but panicked at
   `context_get().is_null()`. Aligning to 0.64.0 fixes execution. Pin the complete
   matrix, not just the compiler or engine independently.
3. Rust cdylib output is a core dynamic module with unresolved env imports in
   this configuration. Final command linkage with retained custom exports
   produces actual deployable components. Check the binary header and validate;
   `component wit` alone can also inspect a core module's type metadata.
4. Filesystem and TCP probes must be async exports when their P3 operations may
   suspend; the original sync export trapped while trying to block.
5. Socket connect requires an ephemeral bind grant before the connect grant.
   Permit only the necessary source bind and destination; do not inherit all
   networking to make a test pass.
6. A trapping instance is disposable. Do not reuse it to test another negative
   case: `cannot enter component instance` is not proof of that second property.
7. Drive nested calls in separately scheduled tasks/stores using copied messages,
   no held store locks, depth/payload/concurrency limits, deadlines and abort-on-drop
   child handles. Four concurrent depth-three chains pass without deadlock.
8. Use real stream/future handles only transiently. Slow-consumer and reader-drop
   tests prove backpressure and cleanup, not durability or checkpoint recovery.
9. WASI HTTP TLS is exercised with a local CA injected through the test host's
   transport hook. Both normal chain/name validation and egress denial are tested.
   This hook is not a production provider; enterprise TLS design remains later work.
10. Enabling compiler-required Component Model threading intrinsics does not make
    cooperative guest threads a requirement. Guests use async futures only.

No ABI is frozen, no production loading/signing path is introduced and no sixth
core abstraction is added. The native host in this spike is only a test harness.
Retain five abstractions, generic dispatch and future digest/allowlist checks.

## Limitations / rollback

Only macOS arm64 is qualified. Installer archives are SHA-256 verified against
upstream metadata; Wasmtime/wasm-tools workflow attestations were verified against pinned source identities; SDK artifact attestation has not been established.
No deterministic clean-build claim, production credential, deployment, kernel
SDK bridge or data migration is involved. Remove only spike/scripts/added evidence
to roll back. Keep PR-00 accepted. PR-02 requires the owner's feasibility review.
