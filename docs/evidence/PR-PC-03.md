# PC-03 local business event qualification

20 December 2026. Branch pc/03-business-events, parent 15e36dad56cd04096af2058f18b802a291beeb476003ad79d4cf9de4310bcb50, implementation through e242a4487dd0785d0a7e5c89f34b3daf58571e1a867b69ef94bac02457c4c8a5. Independent local review accepted 5d198c2b1fe212f14e728dd6556378c07cfb323f2d1f014a6801307c6d8e713e on 20 December 2026. [Trust and failure model](../adr/0053-business-events.md), [operator contract](../../crates/events/README.md), [migration ledger](../../prs/MIGRATION-MATRIX.md).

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

Use the corresponding test executables printed by Cargo on other hosts. The sandbox denied loopback bind. The two ignored integration tests ran with loopback allowed. A first build referenced an unavailable random array helper and an optional NATS credentials feature. The corrected build uses getrandom::fill and a scoped service token. Both profiles passed formatting, strict lint, five journal tests and process restart. Eight host tests, two kernel tests, four security tests, 69 SDK tests, 12 constitution documents and the native dependency and WIT gates passed. The idle-machine kernel microbenchmark was skipped. The cached advisory scan exited zero with the existing chrono 0.4.45 warning RUSTSEC-2026-0543 and no online index refresh. Recheck the current advisory database and full workspace, distribution and install matrix in hosted qualification. No release, external deployment, live HTTP webhook, production broker/TLS, UI, browser, cloud or inference claim.

## Results and review boundaries

- Real signed P3 travel on local and scoped disposable JetStream. Discard the first committed step reply, reopen the journal, observe traveller_decision, upgrade the signed JSON and accept the human response. Both finish with the original journey.reviewed projection, one disruption row and two saved effect receipts per execution. Fresh work uses the new plan. An unrelated signed invoice intake independently emits its review decision through the same host. The [post-fix signed run](pc03/signed.log) passed in 132.94 s including compilation, host load and intentional waits.
- The broker test took 1.43 s. Repeat a publish after missing sender acknowledgement, drop a pulled message before receipt, observe redelivery, drop a second acknowledgement after inbox commit and reopen before redelivery, reject duplicate work and quarantine malformed bytes. Lease expiry, stale fence, timer, per-key ordering, capacity, role/tenant denials, schema drift, webhook signature, dead-letter replay and committed internal forwarding are exercised separately. These are explicit boundary interruptions and process restarts, without power-cut or multi-machine failover claims.
- With [synthetic completed receipts](pc03/journal.log) before the lease fix on disk, 128 unordered events and one worker gave 281.1 events/s including ingress and 694.0/s drain, completion age p50 233 ms and p95 264 ms. Four workers gave 275.7/s and 626.2/s, p50 230 ms and p95 262 ms. No losses. Reclaim took 471 microseconds after advancing the test clock beyond the 60 s lease. These figures measure the journal only. No predecessor business bus baseline exists. Start with one worker.
- SHA-256 Cargo.lock 9419d7740ded68332a928fb4a7c15779f440d6037dab87c230209ca91344db45. Added crates.io async-nats 0.53.0 Apache-2.0 and base64 0.22.1, serde_nanos 0.1.4, serde_repr 0.1.21, tryhard 0.5.2 dual MIT/Apache-2.0. Existing host and kernel inventories remain 171 and 170 packages. Two composed applications reuse the router, flow and travel SoR runtimes and one signed infrastructure component. No guest ABI, host import, renderer or gateway discovery change. Plans activate on the existing adapter. The first installation needs the new native adapter and service permissions.
- SHA-256 travel 593c5c665c59331d9b6cfd268711e80160f7ad18e74d2775b50603827b139af2, invoice 474b57b1b51898301da9968b723a488d8dd26e86d59055bd0b525dc2a6606cf6. Subscription b9f662f5b541cbd928fcc872e8d87983082cd0076acf8d6d6fc1770494ae01e9 changed to 001e1e77bd6966339c1cec0f3f5608249ecbdb63c5dcf936683e476c54f0c912 without replacing either application.
- Native debug signed test 125837392 bytes SHA-256 d5e75fcee53228147cd2fa8e4051e430a051ef72104a493ff7ecc5c90fae3d03 and transport 18713392 bytes SHA-256 c14e36091ba166a919f735eb5367f254a88565aec3b20b19ac843c080f8efe11. No release memory or latency claim. PC-14 owns controlled performance qualification.
- No obsolete business API was found. Preserve the signed infrastructure queue. The local path needs no broker and one authoritative database. A downstream direct record mutation producer still needs PC-07's transactional integration. PC-12 owns network-facing protocol integration. Dependent work remains gated by each brief's full prerequisite list and separate start approval.


## Independent review and recovery regression

The first review blocked 7e81ec6 because an expired journal lease could consume retries while the kernel still held a live execution lease. The fix returns the live receipt and rechecks without spending attempts or admitting a later ordered event. The regression simulates repeated reclaims until the 300-second maximum kernel lease elapses. A separate real broker test now loses an acknowledgement between durable inbox insertion and broker redelivery.

The additional execution-store suite initially lacked generated fixtures. The retained SDK was missing stdarg.h. Recreated the tools in temporary storage using the checksum in spikes/p3/toolchain/artifacts.json and the qualified nightly 2026-12-05. Place the retained PR-09 child-fixture.wasm under target/pr-09 before running the following commands.

```sh
python3 scripts/cargo-v4.py build --offline --locked --target wasm32-wasip3 -p fastgentic-sqlite-provider -p fastgentic-kernel-fixture -p fastgentic-lowering-fixture --features fastgentic-sqlite-provider/execution-history
RAYON_NUM_THREADS=2 cargo test --locked --offline -p fastgentic-kernel --test execution_store -- --test-threads=1
```

The [fixture hashes](pc03/fixtures.sha256) cover the three rebuilt P3 components and the retained delegation component. The verified SDK build completed with 33 vendor C warnings. ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 241.27s The ignored signed operations observer uses the separate PC-02 fixture set. The signed PC-03 execution and independent SQLite checks above cover the affected path.

The owner approved the non-UI scope before implementation. Independent reviewer pc03_review accepted 5d198c2b1fe212f14e728dd6556378c07cfb323f2d1f014a6801307c6d8e713e after rechecking the live lease correction, five journal tests, operator restart, constitution, diff, signed evidence and native binary digests. Local engineering acceptance covers the journal and both transports. Hosted qualification and distribution remain separate.
