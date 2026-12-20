# PC-04 local identity qualification · 20 December 2026

Owner approved non-visual authentication work. Implementation
`ad1f861f04c3d8bba388068c8e30d3abd70666e9176a5eb655fb4272229da32d`
follows PC-03 at `73c882640c016ac882254a43a70d967abe54e51cce72e5019877d2f7857897c6`.
Review of 794a240 found two issues. Correction
`62fe43f74cb16b22231c878a2ed23fce80f1296f28761c8a2c535e8a792f5a85`
keeps bounded OAuth error responses intact for the library and requires RFC 9068
subjects. A synthetic HTTP 400 access_denied response after real device registration
ended polling within the eight-second test limit. The ordinary device grant still passed.
Independent local reviewer pc04_review accepted `0f4f8c5f8783d02680f1ed8688d22e3c3f31377eaffc6b326e26cf15f78009db` on 20 December 2026. Hosted checks remain separate.

## Reproduction

Apple M3, 16 GiB, macOS arm64, Rust 1.97.0, Node 24.18.0, Playwright
Chromium headless shell build 1255, OpenSSL and a private temporary directory.
Use the [Rauthy source](https://github.com/sebadob/rauthy/tree/92871be3c3bd478d9e6e003acfe079aeb2750813)
at the commit below. Use a separate Rust 1.100.0 toolchain for the upstream server.
Hashes in [artifacts](pc04/artifacts.sha256) identify local debug builds, not portable binaries.
REPLAY_KIT must point to the retained signed RD-3 travel replay kit with
[these inputs](../../crates/oidc/tests/signed.sha256). Set CHROMIUM_PATH to the shell executable.

```sh
export OPENSSL_NO_PKG_CONFIG=1 PKG_CONFIG=/opt/homebrew/bin/pkg-config
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
rev=92871be3c3bd478d9e6e003acfe079aeb2750813
mkdir -p target/pc04-public
export RAUTHY_SOURCE="$PWD/target/pc04-public/rauthy-$rev"
(
  cd target/pc04-public
  curl -fsSL "https://codeload.github.com/sebadob/rauthy/tar.gz/$rev" -o issuer.tar.gz
  tar -xf issuer.tar.gz
  cd "$RAUTHY_SOURCE"
  mkdir -p static
  tar -xf assets/static_html/static_v1.tar.gz static/
  tar -xf assets/static_html/templates_html.tar.gz templates/
  cargo fetch --locked --target aarch64-apple-darwin
  cargo run --offline --locked -p rauthy-i18n-prep --features rauthy-i18n/__i18n-prep
  CARGO_BUILD_JOBS=4 cargo +1.100.0 build --locked --offline -p rauthy --bin rauthy
)
npm ci --prefix sdk
cargo fmt --all -- --check
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
cargo audit --no-fetch --file Cargo.lock
npm test --prefix sdk
npm pack --dry-run --ignore-scripts ./sdk/packages/client
npm audit --prefix sdk --omit=dev
npm audit --prefix sdk
cargo clippy --offline --locked -p fastgentic-oidc -p fastgentic-ingress -p fastgentic-host --all-targets -- -D warnings
cargo test --offline --locked -p fastgentic-oidc -p fastgentic-host -p fastgentic-ingress
cargo test --offline --locked -p fastgentic --bin fastgentic operations::image
cargo clippy --offline --locked -p fastgentic --bin fastgentic -- -D warnings
target/debug/deps/fastgentic_ingress-bbdd2e1b79c11f74 --ignored --exact qualification::platform_metrics_http
node sdk/tests/oidc-browser.mjs
cargo test --offline --locked -p fastgentic-oidc --lib --no-run
export RAYON_NUM_THREADS=5
target/debug/deps/fastgentic_oidc-128bafe9ba7949dd --include-ignored --nocapture
```

Use the test executable printed by Cargo when the suffix differs. Only the live checks
need loopback listeners. [Selected output](pc04/results.txt) excludes provider logs.
The SDK ran 69 tests. Formatting, strict Clippy for the three affected crates,
native dependency and WIT checks, four security checks, constitution, eight host,
three ingress, one profile and two image tests passed. The four opt-in identity tests
ran separately with the profile test. The existing HTTP metrics listener passed separately.
The older signed ingress fixture and its child were skipped. Root CLI Clippy passed.
After retrying with npm cache access, the package dry run included the OIDC JS and types. Both npm audits reported zero vulnerabilities. The offline Rust audit
used 1,662 cached advisories with a registry lock warning and one existing allowed
chrono 0.4.45 maintenance warning RUSTSEC-2026-0543. Fresh hosted audit remains required.

## Results and limits

- Real native Rauthy 0.38.4 with disposable Hiqlite, temporary HTTPS trust and synthetic
  test accounts exercised browser login, group and role requirements, service login,
  elapsed access expiry, refresh and successful revocation responses. HTTP could not
  confirm revocation. The HTTPS rerun passed. Container registry access failed, so the
  upstream source was built locally. Missing generated assets and upstream compiler
  requirements were resolved by the preparation steps and separate toolchain above.
- Independent oidc-provider 9.16.2 with disposable test interactions issued tokens
  for device and service grants. A provider restart rotated the key. New credentials
  worked and old, expired, altered, wrong issuer, audience, role and subject failed.
  Host checks denied anonymous, synthetic development, hinted and wrong-tenant access
  and refused both machine kinds on decision delivery. The device library path was
  tested with Chromium, without driving the interactive terminal wrapper.
- The SDK exercised HTTPS PKCE, invalid callback/state, single use, shared refresh,
  revocation and local sign-out. Provider-hosted UI only. No Fastgentic screens changed.
  Signature validation and host access were also tested separately in Rust.
- The signed travel application opened a case locally. Under Rauthy the host returned
  the identical receipt and completed a new case. Reloading the original configuration
  preserved the receipt. This tests host/store compatibility, not a distributed upgrade,
  recovery of a live waiting effect, issuer database restore or packaged release.
- JSON controls admission independently of business logic. The generic protocol works
  with metrics and a signed app without changing clients or the WASM. An upgraded gateway
  is required once. The profile adds a separate optional identity dependency and no Java.
  No production account store, invitation path or grant parser was removed. See the
  [migration ledger](../../prs/MIGRATION-MATRIX.md#pc-04-identity-boundary) for owners.
  No UI, cloud, throughput, other OS, WebAuthn or full enterprise federation qualification.
  No paid calls, hosted publication or deployment.
- New Rust lock entries use MIT or dual MIT/Apache-2.0 except untrusted 0.7.1 (ISC).
  Browser oauth4webapi 3.8.9 and test-only oidc-provider 9.16.2 use MIT.
  Rauthy is a separately operated Apache-2.0 server. Delivery must preserve notices.
  [ADR](../adr/0054-oidc.md) covers cache and access lifetime limits.
  [Operations](../operations/oidc.md) covers installation, recovery, revocations and rollback.
