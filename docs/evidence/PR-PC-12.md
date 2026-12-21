# PC-12 shared interfaces and scheduling

Local candidate on 21 December 2026. Engineering qualification remains open. Rust 1.97.0, WASI P3 nightly 2026-12-05 with SDK 34, Node 24.18.0. The owner approved the prototype and the working standalone board with signed JSON creation. Review the [desktop](pc12/workspace-1440-light.png), [dark desktop](pc12/workspace-1440-dark.png), [mobile](pc12/workspace-390-dark.png) and [failure detail](pc12/failure-390-light.png).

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

## Remaining gates

The reviewer accepted the direct-target fixes at 292569f and flagged worker consumers of scheduled events. Commit 0115217 restricts these consumers to signed flows. Final independent review, hosted device results, combined renderer regression and a correlated cross-firm recovery rehearsal remain open. Retain existing supervision and independent clients. To roll back, pause future dispatches, preserve the journal and pinned releases, and remove schedule discovery from the workspace profile. Reconcile outstanding receipts before reactivation. This candidate does not yet unblock dependent acceptance.
