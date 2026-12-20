# PC-06 · Local signed flow qualification · 20 December 2026

The owner approved this nonvisual scope end to end. Branch
`pc/06-flows-rules` starts at the accepted PC-05 commit
`2bc6dd4675ba5208ed554de1b75558e20fa413fcce311848a88635cff974d1d9`.
The implementation is `15f1168f1aa3496ba1c1ac97f2a808544030446f65ae1f3fbc707f0a30857b9f`.
Independent local reviewer pc06_review accepted `ee9d5756ef0d7c0327b70fcf1945af9dadaf84682353ca83b8c382136362d9e2` on 20 December 2026. Hosted checks remain separate.

## What changed

The [flow contract](../../CONTRACTS.md#deterministic-rules-in-fastgenticflow1)
adds checked scalar CEL, ordered decisions, exact decimal multiplication,
calendar differences, deadlines and explicit retry receipts. The existing
signed records validator rejects incompatible graphs. The shared flow
runtime executes the same JSON. No gateway, native host, renderer, ABI,
execution-store migration or domain-specific implementation was added.
[ADR 0056](../adr/0056-flow-rules.md) gives recovery and trust assumptions.

## Reproduction

Apple M3, 16 GiB, macOS arm64, Rust 1.97.0, Node 24.18.0. Restore the
[SQLite fixture](pc06/artifacts.sha256) per [PC-03](PR-PC-03.md) and the
retained PR-15 registry matching the flow descriptor, router descriptor
and router binary in the [registry pins](../../crates/events/tests/registry.sha256).
The signed tests verify these inputs. Use separate roots for the qualified
nightly-2026-12-05 Rust toolchain with WASI SDK 34 and the WAC/wasm-tools
1.264.0 tool directory. REGISTRY names the read-only fixture directory.
Run from the repository root with sqlite3 on PATH. The tests strip and pin
both candidates in a private registry and use a deterministic test key.
They create fresh stores and never modify stock assets.

```sh
export OPENSSL_NO_PKG_CONFIG=1 PKG_CONFIG=/opt/homebrew/bin/pkg-config
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
export RAYON_NUM_THREADS=3
cargo build --offline --locked -p fastgentic-compiler -p fastgentic-host
P3_DEV_ROOT="$SDK_ROOT" CARGO_TARGET_DIR="$PWD/target/build6" python3 scripts/cargo-v4.py build --offline --release --target wasm32-wasip3 -p fastgentic-records --bin flow-runtime --bin validate-records
export P3_DEV_ROOT="$TOOLS_ROOT"
cargo test --offline --locked -p fastgentic-records --lib -- --nocapture
cargo test --offline --locked -p fastgentic-compiler --lib
cargo test --locked --offline -p fastgentic-compiler --test flow_rules signed_rules -- --ignored --nocapture
cargo test --locked --offline -p fastgentic-compiler --test flow_rules signed_effects -- --ignored --nocapture
cargo build --offline --locked -p fastgentic-kernel --example file-owner
cargo test --offline --locked -p fastgentic-kernel --test execution_store --test invoice --test resource_admission --test signed_runtime --test scoped_files
cargo fmt --all -- --check
cargo clippy --offline --locked -p fastgentic-records -p fastgentic-compiler --all-targets -- -D warnings
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
cargo audit --no-fetch --file Cargo.lock
npm ci --offline --prefix sdk --no-audit
npm test --prefix sdk
```

## Measured results

* Pricing compiled twice with only JSON version and rate changed. The
  original signed execution reached review, persisted to SQLite and lost
  its kernel. A fresh kernel loaded both artifacts. Approval completed the
  old digest with 9000 net and 1800 tax in GBP minor units. New start and
  replay produced 9000 and 900 under the second digest. Unknown variable
  failed during lowering. The corrected test passed in 229.12 seconds,
  including debug compilation of WASM by Wasmtime.
* Scheduling used the same flow guest. A future timer made zero writes.
  Two runs across leap day computed two days. Each recorded two distinct
  attempt receipts with the same input digest and compensated the local
  reservation. Success produced one receipt. A failing signed provider
  produced one unknown effect and the reconciliation subscription.
  The test observes journal rows independently with read-only sqlite3.
  The fixture simulates provider outcomes. It makes no external writes.
* Seven records tests and one compiler library test passed. In 1000
  native debug samples of two integer calculations, p50/p95 in ns were
  1875/1916 for direct checked arithmetic, 3250/3334 for prepared CEL
  and 8083/17166 including plan preparation. The last is closest to
  guest behaviour. These local microbenchmarks exclude dispatch,
  persistence and guest instantiation. They do not estimate service
  throughput. The compiler reports initial memory and tables in the
  [product manifest](pc06/products.json). Peak resident usage was not
  isolated during concurrent regression testing.
* The [input and guest digests](pc06/artifacts.sha256) include the unchanged
  native host and React entry point for reference. The integration test
  drives the kernel directly. No browser or gateway transport is exercised
  by the two new flows. The [component world](pc06/world.txt) retains P3
  and the existing execution interface. All 147 guest source pins match.
* Formatting, strict Clippy, WIT/native boundary, four security checks
  and 69 SDK tests passed. npm blocked install scripts for esbuild and
  fsevents. The [dependency list](pc06/dependencies.json) covers the
  13 crates added to the crates.io lock and the existing time dependency.
  Offline audit scanned 568 dependencies using 1662 cached advisories.
  Exit 0 with four inherited warnings, chrono 0.4.45 unmaintained and
  serde, serde_core and serde_derive 1.0.229 yanked. PC-17 should refresh
  dependency checks and requalify the locked tree before distribution.

## Failures, limits and ownership

The first local linker lacked crt1.o and libc. Restoring SDK 34 from the
pinned archive fixed it. Clippy identified a redundant closure, now fixed.
Two early pricing runs reused the same event ID for different executions.
The store returned Conflict. Unique per-execution event IDs fixed the
fixture without changing deduplication. The initial sandbox audit could
not lock the local index, so the full offline check was repeated with
cache access.

This is a local capability qualification. The existing registry needs
the new guest pair before applications can use these actions. No stock
installer, hosted checks, external services, deployment, visual redesign
or full workspace run is claimed. The frozen engine source already
differs from the parent. PC-17 owns trusted engine rebuild and registry
promotion. PC-15 owns legacy application comparisons as recorded in the
[migration matrix](../../prs/MIGRATION-MATRIX.md#pc-06--flow-calculations).
No legacy signed artifact or primitive was removed. Revert new starts to
the old registry while retaining the pinned artifacts for pending waits.
PC-07 becomes eligible after independent acceptance and owner start approval.

[Local output](pc06/results.txt) includes both signed runs, the 127.35 second
effect test, exact journal digests, native vectors, SDK totals and audit.
The constitution check passed on all 12 documents. Execution store recovery,
delegation and invoice restart passed. The separate PC-02 observer test
requires its own fixture and remained ignored. All 14 applicable kernel regressions passed,
including resource admission, SQLite process termination and six signed
runtime checks. The independent reviewer verified all nine hashes, repeated
the seven records tests, strict Clippy and formatting, and inspected both
signed runs. Local acceptance satisfies the final prerequisite for PC-07.
