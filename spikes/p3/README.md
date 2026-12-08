# Native P3 feasibility spike

The root Cargo workspace includes two Rust WASI P3 components and an executable Wasmtime feasibility host. The probe uses the workspace dependency catalogue and lockfile.

Qualified platform: macOS arm64. From the repository root (Python 3.12+, rustup,
Cargo, OpenSSL and a native C toolchain must be installed):

```sh
python3 scripts/install-p3-toolchain.py
python3 scripts/probe-p3.py
```

Installation needs network access. Once Cargo dependencies have been fetched,
the probe runs offline: TCP/TLS servers bind only to loopback, certificates are
synthetic and generated for each run. Sandbox environments must permit local
listeners and JIT execution. Logs and generated keys live under the ignored
`spikes/p3/target` tree; private keys are deleted after the TLS fixture stops.
`P3_DEV_ROOT` overrides the isolated installation directory. `P3_WAC` can select
an already built WAC 0.12.0 explicitly.

The installer verifies fixed upstream SHA-256 archive digests from
`toolchain/artifacts.json`. Rustup verifies Rust distribution checksums; Cargo
verifies downloaded crate checksums. This does not assert independent artifact
attestation verification. See evidence for provenance limits.

The runner pins `nightly-2026-12-05-aarch64-apple-darwin`, sets `WASI_SDK_PATH`
and `CARGO_TARGET_WASM32_WASIP3_LINKER` to SDK 34's P3 Clang, and uses
`-Clink-self-contained=n`. The distributed P3 std is used; no build-std or P2
adapter is needed. It fails on invalid components, non-P3 imports, failed
assertions, unexpected WAC acceptance, or a subprocess timeout. Full runtime
assertions are in `host/src/main.rs`; the host itself has a 30-second deadline.

The Rust guests are final command components with additional exported test
interfaces. The small build.rs files retain those interface exports when linking
the final binary. A cdylib alone is a core dynamic module on this toolchain,
not a deployable component; the runner checks the binary header explicitly.
These build scripts are local test build logic, not extension loading hooks.

`producer` implements async echo, real streams/futures and scoped resource
fixtures. `consumer` invokes it through WAC and exercises P3 filesystem, sockets
and HTTP. `host` uses stock P3 WASI bindings, bounded dispatch across independently
scheduled stores and deny-by-default grants. Its TLS hook injects the synthetic
CA into a real rustls/HTTP transport; it does not replace certificate validation.

Native async execution uses futures and `spawn_local`, not guest OS threads.
Wasmtime's component-threading option enables ABI intrinsics required by the
pinned Rust target; no guest multithreading test or requirement is introduced.
The native TCP test server uses one bounded host thread only.

For checks:

```sh
RUSTUP_HOME=/private/tmp/fastgentic-p3-qualification/rustup cargo +nightly-2026-12-05-aarch64-apple-darwin fmt --manifest-path Cargo.toml --all -- --check
RUSTUP_HOME=/private/tmp/fastgentic-p3-qualification/rustup cargo +nightly-2026-12-05-aarch64-apple-darwin clippy --manifest-path Cargo.toml -p p3-feasibility-host --locked --offline --all-targets -- -D warnings
```

See `docs/evidence/PR-01.md` for the full validation matrix, guest-target lint
command, measurements and limitations. No PR-02 implementation is included.
