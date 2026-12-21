# PC-12 shared interfaces and scheduling

Local acceptance on 21 December 2026 on Apple M3 with 16 GiB RAM. Rust 1.97.0, WASI P3 nightly 2026-12-05 with SDK 34, Node 24.18.0. The owner approved the prototype and the working standalone board with signed JSON creation. Review the [desktop](pc12/workspace-1440-light.png), [dark desktop](pc12/workspace-1440-dark.png), [mobile](pc12/workspace-390-dark.png) and [failure detail](pc12/failure-390-light.png).

## Local results

- At 0115217 the [signed timer run](pc12/signed.log) passed in 233.28 seconds. The flow and typed event completed, the human task remained pending without a decision, and the bounded worker rejected the unavailable model. This proves worker dispatch and failure handling only. A queued grant was revoked before dispatch and no execution started. Reopening the journal and installing revision two retained the previous receipt. The test needs the PC-09 work proof, PC-08 registry and two pinned SQLite guests identified in [the test](../../crates/events/tests/schedules.rs).
- At 45a540d the event and host suite passed 21 tests including calendar boundaries and schema checks. Three tests are opt-in. The signed timer ran separately. The synthetic disk benchmark and legacy signed travel replay kit were skipped. The pinned travel kit was unavailable. Both CLI binaries passed 30 tests earlier in the candidate. Formatting, strict Clippy, constitution, native boundary and secret checks passed. The offline advisory scan reported the chrono maintenance warning tracked in the technology ledger. The local crates.io index lock was unavailable.
- The adapter at 292569f passed [independent wire checks](pc12/protocol.log) with a signed read-only flow through REST, A2A 1.0, AG-UI and MCP 2025-11-25. The test checked wrong tenant, unsupported version, unlisted tool, a new session on a new host, structured fallback and resource integrity. The guest SHA-256 was 1774e03adea6809734a786c2735d2c0da3552bbb3817e1fc0ac5206acaa94cd2. This does not prove interrupted remote mutations.
- 73 SDK tests passed. Clean installations of client, React and React Native packages passed after retrying with access to npm's cache. The browser used a fresh signed timer profile, local SDK bearer authentication and Chromium. All 16 captures at widths 1440, 1024, 390 and 320 passed the overflow and serious/critical axe checks. Keyboard controls, history and stale generation rejection passed. Screenshots cover the standalone board. Metro bundle SHA-256 values were f09c627b483294c043104f3d53de650683b83456584502a62bfcdf86d297a5f0 for Android and 1e894311e9e6538a83152663e199975425fddc3c0ce95bfe03d5116c115bd597 for iOS.

## Reproduction

Set WORK_PROOF to the signed work fixture and P3_DEV_ROOT to the qualified tools. Use a new SCHEDULE_PROFILE directory for each run. Build the catalogue with compileCatalogue in examples/federation/catalogue-bundle.mjs and set FASTGENTIC_CATALOGUE_SCRIPT to the generated file. For the protocol check set WASM_TOOLS and WAC to qualified binaries and put the CLI, compiler and host in target/debug.

```sh
cargo test --locked --offline -p fastgentic-events -p fastgentic-host
cargo test --locked --offline -p fastgentic-events --test schedules signed_timer -- --ignored --nocapture
cargo clippy --locked --offline -p fastgentic-events -p fastgentic-host -p fastgentic --all-targets -- -D warnings
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-local-infrastructure --features protocol-adapters
target/debug/fastgentic-compiler build examples/federation/fixtures/protocol-parity.json "$WORK_PROOF/registry" target/parity12
node examples/federation/protocol-parity-check.mjs target/parity12/application.wasm target/wasm32-wasip3/debug/local-infrastructure.wasm target/wasm32-wasip3/debug/sqlite-provider.wasm
(cd sdk && npm test && node tests/build-examples.mjs && python3 tests/pack.py && node tests/bundle-native.cjs)
target/debug/fastgentic sdk serve "$SCHEDULE_PROFILE" --port 0 --token-file "$TOKEN_FILE"
# With that server running in another terminal
(cd sdk && node tests/schedules-browser.mjs "$URL" "$TOKEN_FILE" "$SHOTS" "$AXE_JS")
```

## Independent acceptance

The independent reviewer passed `b2f9dafc544664b0aa8f95b8c56ccac331d5a6ec6a5ff2a777a497773eb02478` on branch `pc/12-interfaces`, after PC-11 base `8d8c38ebced661e35a3a884ca52da9507c0152b97bc551b633a383b93f5d3b66`. Three targeted SDK tests passed independently. The review caught unsafe numeric revisions, negative UTC instants, controls staying busy after a client change, missing workspace discovery and failure to start the scheduler after a failed warmup. The fixes at `d5c3c70` also passed a negative launch check with missing release files. No endpoint was advertised and the private token was removed.

### Qualification results

- The [six native builds](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50812275338) used the exact source recorded in the [engine inventory](../../scripts/binstall/engine-pins.json). The distribution source checks passed. The [hosted iOS and Android run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50786627899) passed at `dd61679` with real native starter interactions. Schedule board screenshots are web evidence. Publication requires separate release checks.
- The event and host suites passed 22 checks. Three opt-in tests were excluded by default. The [signed schedule test](pc12/timer-final.log) passed separately in 221.99 seconds including rejection of an unsafe signed revision. Worker dispatch exercised an unavailable model and the recorded rejection. It does not measure inference quality. The prior travel kit remained unavailable. The synthetic disk benchmark was outside this functional run. PC-14 owns latency, memory and throughput comparisons. The local advisory scan reported one allowed unmaintained chrono 0.4.45 warning.
- All 74 SDK tests passed. The embedded application produced byte-identical JavaScript with the schedule binding enabled and omitted. A string in place of the boolean was refused. The gallery exercised keyboard access and pagination in eight viewport/theme combinations. Real SQLite task transactions via the test transport passed for inbox, contract, discount and history. At 320 px the discount images differed by 30 light and 22 dark pixels within the visual test tolerance. All 16 schedule captures passed with the new signed journal, including chart, failure dialog, stale generation and controls. The approved screenshots above remain representative.
- [Independent receiver](pc12/receiver.log) used a real persistent service with synthetic invoice documents and ephemeral signers. The sender discarded both replies. After shutdown and restart it resubmitted each signed envelope once. Both DOCX and PMD returned the original verified acknowledgement, the stored bytes remained identical, the inbox contained two entries and changed message IDs were denied. The client bounds connection refusal retries to 50 attempts and never retries uncertain business mutations. Keep the generic supervisor. PC-17 owns the integrated sale rehearsal.
- [Protocol parity](pc12/parity-final.log) used the new Apple Silicon engine and the rebuilt catalogue-enabled P3 guest. A debug host missed the 180-second handoff deadline. The previously qualified optimized host and the new Apple Silicon engine from build 50812275338 produced [identical results](pc12/compatibility.log) with fresh A2A and MCP sessions, cancellation and a signed SDK approval. The signed catalogue application SHA-256 was `5f9a7b98328e4305fe951ffd50ebfb5a54eadabc26d0a0454092ff82414712aa`. The receiver guest was `3eb2ff364a26a6ee646f24dce64a174222c8d0a1db96c2ebc8d9e2580dac2485`. No kernel ABI change was required.

### Additional reproduction

Use the built packages and the qualified P3 tools on PATH. For the browser tests supply an installed Chromium and axe-core, and set WORK_SHOTS to a new directory. Use the hosted signed catalogue fixture and its history-enabled SQLite guest for the protocol handoff. Set FASTGENTIC_HOST to the qualified executable. The receiver independently uses the checkout CLI and a synthetic fixture with a fresh listener.

```sh
(cd sdk && npm test && node gallery/build.mjs && node gallery/check.mjs)
cargo test --offline --locked -p fastgentic-sqlite-provider --features audited-workforce browser_work -- --ignored --nocapture
python3 scripts/cargo-v4.py build --manifest-path components/providers/attestation/Cargo.toml --offline --locked --target wasm32-wasip3 --release
node sdk/tests/receiver-recovery.mjs target/debug/fastgentic target/debug/fastgentic-compiler target/wasm32-wasip3/debug
node examples/federation/signed-handoff-task-check.mjs "$CATALOGUE_APPLICATION" target/wasm32-wasip3/debug/local-infrastructure.wasm "$CATALOGUE_SQLITE"
target/debug/fastgentic-distribution check-sources
```

To roll back, pause new dispatches, retain the journal and digest-pinned releases, reconcile unresolved receipts and remove the schedule binding from the workspace. Existing signed application contracts and the independent protocol fixtures remain supported.
