# PC-02 · Signed local operations

20 December 2026. Local implementation 3edd4e1efa2e256feb95aa382ed0c763c19e292b25a3c57802c453040078b716 on 324a3e8. The owner approved the prototype before implementation and the working screens after qualification. Independent review pending. [Architecture and rollback](../adr/0052-execution-audit.md).

## What ran

A signed P3 test coordinator delegates to the retained invoice assessment WASM. Real dispatch calls signed knowledge and model fixtures. This measures orchestration with synthetic replies, without inference or billable work. The coordinator waits for a separate reviewer. After restart, an unassigned principal is denied. The reviewer delivers the decision twice. A deterministic step completes after diagnostics are disconnected. The [27 sampled records](pc02/diagnostics.json) include two acknowledgements and the [two executions](pc02/operations.json) share a trace starting ce5c72a8eaea. One delivery is durable. The parent has nine entries and the child eleven. Three effect receipts and two replays appear in diagnostics. The signed test passed in 188.98 s. The existing three signed store tests passed in 249.38 s, including failure, cancellation, reconciliation and delegated recovery.

The [restarted kernel](pc02/metrics.json) reported eight calls, no failures, 291679 cumulative microseconds, eight diagnostics dropped, two preparations and 5059626 retained source bytes. The channel test also filled and disconnected a capacity-one sink. There is no local log file in this mode. An independent disposable database copy retained all 20 entries after outbox deletion, denied ordinary update and delete and detected changed bytes after removing the trigger. Retention is indefinite. The browser reauthorized export, verified a detached signature made with a separate ephemeral test key, and detected an altered byte. This tests the verifier. Production custody and off-machine retention remain operator responsibilities.

[Desktop](pc02/overview-1440.png), [dark](pc02/dark-1440.png), [mobile](pc02/dark-390.png), [trace](pc02/trace-390.png), [audit](pc02/audit-1440.png) and [runtime](pc02/runtime-1440.png) use actual signed responses. [Browser log](pc02/browser.txt) includes a deliberate one-shot 503 and successful retry. Keyboard activation, Escape, search, empty state, theme round-trip pixel equality at 1440, 1024, 390 and 320 px and axe checks on 14 captures passed. Loading and error images were captured separately. An initial dialog selector hit background navigation, and a concurrent reader hit the store lock. Scoped the selector to the modal and ran after writer tests. Fixed a wrapping time tick and squeezed mobile labels. Observer cold compilation in this unoptimized profile took tens of seconds per CLI call. Carry the existing adapter into PC-19 retirement and cold-start work into PC-14.

## Paired measurement

Same signed PC-00 echo via PC-01 harness, macOS arm64, debug build, no subscriber or external exporter. Thirty alternating pairs per build. Nearest-rank median and p95 from [before](pc02/baseline.json) and [after](pc02/instrumented.json), in ms.

| Path | Before median | Before p95 | After median | After p95 |
|---|---:|---:|---:|---:|
| Reuse | 2.596 | 3.017 | 2.498 | 2.585 |
| Rebuild interface | 3.298 | 4.178 | 3.100 | 3.221 |

Within a provisional 10% p95 overhead budget on this workload. Preparation 6672.5 to 6423.8 ms and admission 15.10 to 14.51 ms are single samples. No speedup claim. This excludes durable write overhead and collector costs. There is no disk cache fallback in the PC-01 profile.

## Reproduction

Rust and Cargo 1.97, Node 24.18, Playwright 1.61, P3 nightly 2026-12-05 and WASI SDK 34. Set P3_DEV_ROOT per PC-01. Supply its original signed echo under target/pc01/echo, the retained PR-07 invoice-ai application as target/pc02/agent.wasm and the existing PR-04 and PR-09 fixtures. Keep the two kernel fixture variants separate. Use the source qualification manifest for the actual native host and compiler, AXE_PATH and CHROMIUM_PATH for local tools. Run the browser after the signed operations test exits.

```sh
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-sqlite-provider --features execution-history
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-postgres-provider
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-kernel-fixture --features delegation
cp target/wasm32-wasip3/debug/kernel-fixture.wasm target/pc02/review.wasm
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-kernel-fixture
cargo build --locked --offline -p fastgentic-host -p fastgentic-compiler
cargo test --offline --locked -p fastgentic-kernel --lib
cargo test --offline --locked -p fastgentic-kernel --lib paired_signed_calls -- --ignored --nocapture --test-threads=1
cargo test --offline --locked -p fastgentic-kernel --test execution_store operations::signed_operations -- --ignored --nocapture
RAYON_NUM_THREADS=2 cargo test --locked --offline -p fastgentic-kernel --test execution_store -- --test-threads=1
cargo test --locked --offline -p fastgentic-host --lib
cargo test --offline --locked -p fastgentic-ingress platform_metrics_http -- --ignored --nocapture
npm ci --offline --prefix sdk --ignore-scripts --no-audit
npm test --prefix sdk
node examples/explorer/retention-check.mjs
node examples/explorer/operations-check.mjs
cargo fmt --all -- --check
cargo clippy --offline --locked -p fastgentic-kernel -p fastgentic-host -p fastgentic-ingress --all-targets -- -D warnings
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
cargo audit --no-fetch --file Cargo.lock
```

Two kernel unit tests, seven host tests, 69 SDK tests and four security tests passed. The gateway test passed on loopback outside the sandbox after EPERM. Disabled returns 404, invalid and tenant observers 403, operator 200. Formatting, strict targeted Clippy, native dependency boundary, WIT and constitution checks passed. Local advisory audit scanned 488 dependencies with one allowed chrono warning RUSTSEC-2026-0543 and an unavailable registry index lock. Initial native link ran out of disk during stripping. Removed disposable scratch files and rebuilt. Browser host build predates the separate metrics HTTP entry point. [Hashes](pc02/sha256.txt) identify tested artifacts, not release pins.

## Review boundaries

1. No workflow JSON or app ABI change is needed to observe executions. The operator layout is a shared fixed JSON-render spec. This does not add remote app control over operator screens.
2. Signed echo, lifecycle fixtures and invoice assessment use common instrumentation. No production domain branch was introduced.
3. Existing deployments need the updated provider, operator grants and SDK. After that the observer discovers executions by journal data.
4. Diagnostics are optional. Recovery uses existing transactions. Read contention and per-query CLI startup remain.
5. Local SQLite, signature verification, audience, outage and warm timing evidence above. PostgreSQL built only. Live PG, full workspace, multi-platform packaging, hosted checks and external collectors were not run. Source guest inventory updated. No native release pins changed. Requalify before distribution.
6. Replaced the kernel ad-hoc diagnostic path. Keep outbox and prior protocol logs pending equivalent history. Existing receipt inspector covers reported tokens and retrieval metadata. Cost, queue age, DLQ depth and authenticated external OTLP delivery have no qualified source here. No fabricated series. No deployment, merge or push. Keep dependents gated until acceptance.
