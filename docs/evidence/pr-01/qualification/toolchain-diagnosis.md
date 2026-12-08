# Toolchain diagnosis, 2026-12-06

Initial environment:
- Stable Rust 1.96.0 ac68faa20, LLVM 22.1.2, Cargo 1.96.0.
- Installed nightly Rust 1.93.0 fb23dd3c6, LLVM 21.1.3.
- Its bundled component linker: 0.5.18, at
  ~/.rustup/toolchains/nightly-aarch64-apple-darwin/lib/rustlib/aarch64-apple-darwin/bin/wasm-component-ld.
- Apple Clang 17.0.0 clang-1700.6.3.2. No P3 SDK/sysroot configured in the build.
- wasm-tools 1.224.0, WAC 0.6.1, Wasmtime 29.0.1,
  wit-bindgen CLI 0.37.0, guest library initially 0.57.1.
- rustup's detected default host was x86_64 under emulation; `rustc -vV`
  confirms the executing compiler host is aarch64. Use explicit architecture.

Initial link: `-l c`, searching the missing target self-contained directory;
`build-std` compiled Rust libraries but did not install a P3 C archive or crt
objects. Thus missing `-lc` was environmental. See initial-missing-libc.log.

Qualified target spec is retained in target-spec.log. It identifies env=p3,
LLVM target wasm32-wasip3, default wasm-component-ld, static CRT preference,
crt1-command.o/crt1-reactor.o fallbacks, and cooperative-threading ABI options.
External Clang linking changes to the wasm-lld-cc argument flavor and turns off
Rust self-contained CRT selection via `-Clink-self-contained=n`.

SDK Clang expands its config sysroot to:
`$WASI_SDK_PATH/share/wasi-sysroot`. Search order includes Clang 23 builtins,
`lib/wasm32-wasip3/noeh` and `lib/wasm32-wasip3`. No P1/P2 library directory is
selected. `wasm32-wasip3-clang` drives component-ld 0.5.30 and wasm-ld 23.1.0.
The same SDK archive also contains P1/P2/experimental-coop directories; none is
substituted or copied into the qualified P3 path.

Verified P3 objects within the checksum-verified SDK archive:

| File under share/wasi-sysroot/lib/wasm32-wasip3 | SHA-256 |
| --- | --- |
| libc.a | bd0f06be40a281f248fcc2718532e0529beefc010e80537f4d1a1da4816dc582 |
| crt1-command.o | c04481eba27a3401d63e9d1bdbaeb00c08860ae01899688e148e6ce993501454 |
| crt1-reactor.o | 7332f4f5e6c92b0272ebaf1bc1e98d9c17c4c69aca1b98759b6ffc944a5fa30e |

See sysroot-search.log, clang.log, lld.log, component-linker.log and rust.log.

## Provenance boundary

All three downloaded tool archives were hashed before extraction and matched
fixed GitHub release asset SHA-256 digests in toolchain/artifacts.json. Rustup
checks distribution checksums; Cargo checks package checksums and locked version
resolution. The installer was executed successfully (install.log).

SDK tag object: 86e11644f8d69d78e4103c6c0abecb5e364c063f; target commit:
5a0bf653a1a06e1c18867567c5937006d3394a69. GitHub reports the tag object unsigned.
GitHub reports the target commit signature valid (sdk-commit.json). The asset attestation endpoint returned HTTP 404. This is retained verbatim in
sdk-tag*.json and sdk-attestations.json. It is not independent attestation
verification and does not prove there are no attestations elsewhere.

WAC is built from Cargo's pinned wac-cli 0.12.0 source/lock rather than downloaded
as an unchecked executable. Its upstream lock prints yanked dependency warnings;
this external dev-tool lock is separate from the audited Fastgentic spike lock.
Neither WAC's complete dependency graph nor the downloaded SDK/CLI binaries has
received a comprehensive vulnerability assessment here.

Wasmtime and wasm-tools provenance was subsequently verified using gh 2.95.0
with --cert-identity, --cert-oidc-issuer, --source-digest and
--deny-self-hosted-runners. Both exit 0 with a nonempty structured result.
Exact commands, signatures, statements and identity results are retained in
*.strict-attestation*.json. Wasmtime source is
4a166e807614dfd4fd21a7deff9b53983e1b7651, release workflow at v48.0.11.
wasm-tools source is 9929c14cfcaf56a0024eb43f7e41495bcda14cbc, publish workflow
on main, matching the tool's reported commit. This does not close the SDK
artifact-attestation limitation or constitute a full binary security audit.
