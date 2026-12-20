# PC-03 local business event qualification

20 December 2026. Branch pc/03-business-events, parent 15e36dad56cd04096af2058f18b802a291beeb476003ad79d4cf9de4310bcb50, implementation 8d5c5a7a444d4722fa5ccd9f86dbbc23b7cc268a996f9c419360bd67cd4e3129. Independent decision pending. [Trust and failure model](../adr/0053-business-events.md), [operator contract](../../crates/events/README.md), [migration ledger](../../prs/MIGRATION-MATRIX.md).

## Reproduction

Apple M3, 16 GiB, macOS arm64, rustc and Cargo 1.97.0, Node 24.18.0, nats-server 2.11.7. Use an isolated clean checkout and qualified P3 tools as in PC-01. REGISTRY is the PR-15 registry and REPLAY_KIT is the RD-3 travel proof kit. Their required input hashes are checked before use in [registry](../../crates/events/tests/registry.sha256) and [kit](../../crates/events/tests/kit.sha256) manifests. Supply WAC 0.12.0 and WASM_TOOLS 1.264.0 from the qualified tool installation. Test signing keys and copied business data are synthetic and temporary.

```sh
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo fmt --all -- --check
cargo test --offline --locked -p fastgentic-events --features jetstream
cargo test --offline --locked -p fastgentic-events
cargo test --offline --locked -p fastgentic-events --features jetstream --lib -- --include-ignored --nocapture
cargo test --offline --locked -p fastgentic-host -p fastgentic-kernel --lib
cargo clippy --offline --locked -p fastgentic-host -p fastgentic-events --features fastgentic-events/jetstream --all-targets -- -D warnings
cargo clippy --offline --locked -p fastgentic-events --all-targets -- -D warnings
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
cargo audit --no-fetch --file Cargo.lock
npm ci --offline --prefix sdk --ignore-scripts --no-audit
npm test --prefix sdk
target/debug/deps/transport-5ba79d67a102e949 --ignored --nocapture
RAYON_NUM_THREADS=5 target/debug/deps/signed-c49fede8691c82dd --ignored --nocapture
```

Use the corresponding test executables printed by Cargo on other hosts. The sandbox denied loopback bind. The two ignored integration tests ran with loopback allowed. A first build referenced an unavailable random array helper and an optional NATS credentials feature. The corrected build uses getrandom::fill and a scoped service token. Both profiles passed formatting, strict lint, four journal tests and process restart. Eight host tests, two kernel tests, four security tests, 69 SDK tests, 12 constitution documents and the native dependency and WIT gates passed. The idle-machine kernel microbenchmark was skipped. The cached advisory scan exited zero with the existing chrono 0.4.45 warning RUSTSEC-2026-0543 and no online index refresh. Recheck the current advisory database and full workspace, distribution and install matrix in hosted qualification. No release, external deployment, live HTTP webhook, production broker/TLS, UI, browser, cloud or inference claim.

## Results and review boundaries

- Real signed P3 travel on local and scoped disposable JetStream. Discard the first committed step reply, reopen the journal, observe traveller_decision, upgrade the signed JSON and accept the human response. Both finish with the original journey.reviewed projection, one disruption row and two saved effect receipts per execution. Fresh work uses the new plan. An unrelated signed invoice intake independently emits its review decision through the same host. An earlier full two-app pass took 134.95 s including compilation, host load and intentional waits.
- The broker test took 0.78 s. Repeat a publish after missing sender acknowledgement, drop a pulled message before receipt, observe redelivery, reopen after inbox commit, reject duplicate work and quarantine malformed bytes. Lease expiry, stale fence, timer, per-key ordering, capacity, role/tenant denials, schema drift, webhook signature, dead-letter replay and committed internal forwarding are exercised separately. These are explicit boundary interruptions and process restarts, without power-cut or multi-machine failover claims.
- With synthetic completed receipts on disk, 128 unordered events and one worker gave 281.1 events/s including ingress and 694.0/s drain, completion age p50 233 ms and p95 264 ms. Four workers gave 275.7/s and 626.2/s, p50 230 ms and p95 262 ms. No losses. Reclaim took 471 microseconds after advancing the test clock beyond the 60 s lease. These figures measure the journal only. No predecessor business bus baseline exists. Start with one worker.
- SHA-256 Cargo.lock 9419d7740ded68332a928fb4a7c15779f440d6037dab87c230209ca91344db45. Added crates.io async-nats 0.53.0 Apache-2.0 and base64 0.22.1, serde_nanos 0.1.4, serde_repr 0.1.21, tryhard 0.5.2 dual MIT/Apache-2.0. Existing host and kernel inventories remain 171 and 170 packages. Two composed applications reuse the router, flow and travel SoR runtimes and one signed infrastructure component. No guest ABI, host import, renderer or gateway discovery change. Plans activate on the existing adapter. The first installation needs the new native adapter and service permissions.
- SHA-256 travel 593c5c665c59331d9b6cfd268711e80160f7ad18e74d2775b50603827b139af2, invoice 474b57b1b51898301da9968b723a488d8dd26e86d59055bd0b525dc2a6606cf6. Subscription b9f662f5b541cbd928fcc872e8d87983082cd0076acf8d6d6fc1770494ae01e9 changed to 001e1e77bd6966339c1cec0f3f5608249ecbdb63c5dcf936683e476c54f0c912 without replacing either application.
- Native debug signed test 125836976 bytes SHA-256 3b7c40e5f4381246a5925456467c441bea2ddf8d7fa5c6b12e9f8f552827dafa and transport 18710704 bytes SHA-256 19e725266c99919d3d774b6ae60792dd77202ae73cd0aca400f80c8c048c819a. No release memory or latency claim. PC-14 owns controlled performance qualification.
- No obsolete business API was found. Preserve the signed infrastructure queue. The local path needs no broker and one authoritative database. A downstream direct record mutation producer still needs PC-07's transactional integration. PC-12 owns network-facing protocol integration. Dependent work remains gated by each brief's full prerequisite list and separate start approval.
