# PC-05 local authorization qualification · 20 December 2026

The owner approved non-visual work. PC-04 at `d915a95` includes accepted
PC-02 and PC-04 review records. The implementation started at `a2a7b65`.
After review the code revision is
`eaf146e7b8bf02397cad81cc83f11222e8872fe5602b1f577f634f1a7876b815`.
Independent local reviewer pc05_review accepted `5cbb1b5e2893ae5fb07097fd6242fdcf8d5283e36756f97fc5c7dc2cdefcb401` on 20 December 2026. Hosted checks remain separate.

## Reproduction

Apple M3, 16 GiB, macOS arm64, Rust 1.97.0, Node 24.18.0. Use the
[PC-03 fixture procedure](PR-PC-03.md) for the three P3 components and
retained child fixture. REPLAY_KIT points to the retained signed travel
fixture matching [the input manifest](../../crates/oidc/tests/signed.sha256).
Restore only the retained PR-05 local.wasm and PR-06 application.wasm
and definition.json to the locations in [the hash list](pc05/artifacts.sha256).
Do not copy an old store. Tests use temporary state and synthetic keys.

```sh
export OPENSSL_NO_PKG_CONFIG=1 PKG_CONFIG=/opt/homebrew/bin/pkg-config
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
shasum -a 256 -c docs/evidence/pc03/fixtures.sha256
cargo fmt --all -- --check
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
cargo audit --no-fetch --file Cargo.lock
cargo clippy --offline --locked -p fastgentic-policy -p fastgentic-ingress -p fastgentic-host -p fastgentic-kernel -p fastgentic-events --all-targets -- -D warnings
cargo test --offline --locked -p fastgentic-policy -p fastgentic-kernel -p fastgentic-host -p fastgentic-ingress -p fastgentic-events --lib --bins
cargo test --offline --locked -p fastgentic --bin fastgentic operations::image
cargo test --locked --offline -p fastgentic-events --test operator
RAYON_NUM_THREADS=5 cargo test --locked --offline -p fastgentic-policy --test access -- --include-ignored --nocapture
target/debug/deps/fastgentic_ingress-45302dbb8866bfd8 --ignored --exact qualification::platform_metrics_http
RAYON_NUM_THREADS=3 cargo test --offline --locked -p fastgentic-kernel --test execution_store --test invoice --test resource_admission --test signed_runtime --test scoped_files
npm ci --offline --prefix sdk --no-audit
npm test --prefix sdk
```

Use the ingress binary printed by Cargo when its suffix differs. Local binary
hashes identify this run. [Selected output](pc05/results.txt) includes timings.
[Dependency changes](pc05/dependencies.json) list the 48 external lock additions
or updates and registry licenses. Cedar 4.16.0 uses Apache-2.0. No new kernel
or host crate dependencies. The inventory initially failed because keccak
required cpufeatures 0.3.2. Pinning 0.3.1 was incompatible. After inspecting
the change we updated just that entry in each inventory. The cached Rust
audit scanned 555 dependencies with 1,662 advisories, a registry cache lock
warning and the pre-existing allowed chrono maintenance advisory RUSTSEC-2026-0543.
Fresh hosted audit remains separate.

## Checks and limits

- Fourteen bearer gateway operations observed a Cedar deny before reaching
  execution. Local named dispatch goes through the same policy gate.
  Startup rejected missing, untracked and malformed required profiles.
  The HTTP metrics test checks compatibility with an ungoverned deployment.
  Typed actor, delegation, owner, approval, version, audit failure and tamper
  cases exercise the real native engine. A trusted test signer issued the
  independent approval. No human signing ceremony or UI is claimed.
- The ordinary scoped decision test took 45.005 ms for 200 checks including
  in-memory audit in a debug build. This is a sample, not a production SLO.
  Offline simulation verified the signature and minimum revision.
- A signed travel invocation initially denied a valid SQL effect on the
  guest callback stack. Evaluating the same request from the executor task
  fixed it. A real SQLite query counted zero rows after denial and one after
  authorization. Revocation blocked receipt replay. A higher-revision
  rollback returned the identical receipt without repeating the write.
- Independent review found that a queued request could lose its dispatch
  approval during admission. The correction carries the originating digest,
  exact dispatch binding and target digest across the wait and checks both
  effect and dispatch again. The deterministic test activates a signed
  denial just after the first dispatch check. It also checks a refused resume
  against the saved revision. The signed invoice fixture exercises direct
  invocation, input restriction and deployment activation under changing policy.
- A real SQLite journal checked event emission and replay under four policy
  versions. The operator restart test ran separately. Six event tests,
  eight host tests, four ingress tests, two kernel unit tests, two packaging
  tests, four security checks and 69 SDK tests passed. No frontend changes.
- The initial broader kernel run stopped on a missing invoice fixture.
  After restoring the retained inputs the invoice restart test passed.
  The separate paired benchmark, PC-02 observer, HTTP child/replay fixture,
  journal benchmark, JetStream, live inference and unrelated full-workspace
  suites were outside this local run. No cloud, hosted release or deployment.
- Business grants change through signed JSON with the same gateway binary
  after its initial upgrade. Existing local profiles still work independently.
  A protected revision floor is required across restarts. The audit callback
  must provide durable acknowledgement when required. The adapter evaluates
  whole input grants before dispatch. It cannot filter an arbitrary mixed
  result set inside a provider. Only authorize scoped provider operations.
  No claim of a deployed row filter, model or human assignment service.
  Signed business invariants and hard scope checks remain. No separate
  application policy interpreter was retired. See the
  [migration owners](../../prs/MIGRATION-MATRIX.md#pc-05-policy-boundary),
  [architecture decision](../adr/0055-authorization.md) and
  [operator procedure](../operations/authorization.md).

## Supplemental regression results

Independent review verified the eight artifact hashes, repeated the six
default policy tests, and accepted the corrected dispatch binding and signed
tests. The supplemental run completed with 14 passes across execution-store
recovery, invoice restart, admission limits, SQLite process termination and
signed runtime tests. The separate PC-02 observer remained skipped.
For a fresh checkout build the helper with
`cargo build --offline --locked -p fastgentic-kernel --example file-owner`
before scoped_files. The helper was already available and was rebuilt during
qualification. The optional adapter passed
`cargo check --offline --locked -p fastgentic-events --features jetstream --all-targets`.
This was a compile check only. No live broker ran. npm skipped install scripts
for esbuild and fsevents. SDK builds and tests passed with the cached packages.
