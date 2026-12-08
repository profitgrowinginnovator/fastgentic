# ADR 0002: Keep the native P3 gate blocked on missing target sysroot

Status: historical blocker resolved by ADR 0003 (2026-12-06).

The observations below describe the initial environment, not the qualified matrix.

The two minimal Rust guests use actual `async func` WIT imports/exports and
wit-bindgen 0.57.1, locked in an isolated workspace. Native type-checking passes.
This is not proof of executable component compatibility.

Installed stable Rust 1.96 and 1.97 reject installation of wasm32-wasip3.
Installed nightly recognizes the target and builds std from source, but both
components fail at `wasm-component-ld`: `rust-lld: error: unable to find library
-lc`. `build-std` does not supply the target's self-contained C sysroot here.
An offline first attempt also needed missing std dependencies; explicit network
fetch removed that secondary blocker and exposed the actual linker failure.

Installed wasm-tools 1.224 rejects async WIT syntax. Installed Wasmtime CLI
29.0.1 is not the engine to qualify. WAC 0.12.0 was built separately in /private/tmp;
its source parser accepts the composition recipe, but no component has linked,
so binary composition and engine interoperability remain untested.

Smallest next experiment: provide a documented P3-compatible WASI libc/sysroot
and component linker for a dated nightly with matching rust-src, then rerun the
same source unchanged. Inspect emitted WASI imports: the current build-std log
includes wasi 0.14.4+wasi-0.2.4 and wit-bindgen 0.45.0 internally. Even a successful
link must NOT be called native WASI P3 until the resulting imports and canonical
async ABI are checked. Do not copy a P2 sysroot or add a P2 adapter silently.

Then qualify an async-capable Wasmtime library/CLI and current wasm-tools against
WAC 0.12.0; pin the entire working matrix only after execution. Upstream exposes
native component async and P3 bindings, so this local failure is not evidence
that P3 is universally unavailable:
https://docs.wasmtime.dev/api/wasmtime_wasi/p3/bindings/index.html

No native SDK bridge, P2 profile, ABI revision or additional core abstraction is
introduced. The owner must review the failed gate and proposed toolchain work
before advancing to PR-02. An explicit P2 compatibility profile would be a
separate owner decision and would not satisfy this P3 gate.
