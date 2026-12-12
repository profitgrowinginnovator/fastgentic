# Rust source construction and release-stage boundaries

The native maintainer commands replace the active pinned-toolchain installer and
local source bootstrap. Historical Python helpers remain preserved; other active
publication, public smoke and image orchestration still require replacement.

Actual source-bootstrap commit:
`9b4658c` on `release/v0.3.0-pipeline-recovery`.
Native Apple Silicon macOS, Cargo 1.97.0, rustc 1.97.0;
isolated P3 rustc 1.102.0-nightly (61893d563 2026-12-04), WASI SDK 34,
wasm-tools 1.264.0 and wac-cli 0.12.0. This does not establish other native
website platforms or public GitHub acceptance.

Commands and results:

- `cargo fmt --all`: exit 0.
- `cargo clippy --locked -p fastgentic-distribution --all-targets -- -D warnings`:
  exit 0.
- `cargo test --locked -p fastgentic-distribution`: exit 0; 17 unit tests passed,
  one real Minisign test ignored by default; cancellation and cold-review
  integration tests each require their separately qualified real fixtures and
  remain ignored by default. Their earlier explicit executions are recorded in
  the adjacent signing, qualifier and review evidence.
- `cargo run --locked -p fastgentic-distribution -- install-p3 /private/tmp/fastgentic-p3-qualification`:
  exit 0 with network access. The first sandboxed attempt verified archives and
  extracted tool trees, then failed DNS access to Rust's metadata server.
  Existing extracted trees matched freshly unpacked checksum-pinned archives;
  changed existing trees are refused, never overwritten.
- `fastgentic-distribution bootstrap-source /private/tmp/fastgentic-rust-source-bundle-9b4658c --offline`:
  exit 0 in the committed release checkout. Frozen sources and explicit guest
  digests passed before compilation. The command built native CLI/host/compiler,
  real P3 guests, both local infrastructure compositions, registered and composed
  the invoice application, assembled licences, templates and SQLite seeds, and
  passed the assembled bundle's native `doctor` command.
- That bundle's `fastgentic init NEW --example travel`, `build application.json
  -o application.wasm`, and `test application.json`: all exit 0; actual signed
  application execution passed `flight-1930` and `train-1840`.

The three fingerprint tests pass publisher-only isolation, recipe changes, dirty
and untracked source rejection, and absent recipe rejection. The new dedicated
build and qualification workflows preserve public packaged output before testing
and split all five journeys into separate jobs. Only successful jobs from the
same immutable workflow run may be reused through GitHub's failed-job rerun;
cross-commit signed receipt reuse is still pending. No cache hit grants a pass.
Private cases, homes, source factories and credentials are not uploaded.

The first hosted split run, `48993024380` at `1443b43`, exposed a cold-install
error: native WAC inherited a WASM-only `-Clink-self-contained=n` flag. The earlier
local check reused its already installed WAC and did not exercise that compilation.
The installer now uses a separate native Cargo command. A fresh owned tool root
with no Rust installation or WAC passed the complete command: isolated Rust
installation took 126.720 seconds, actual locked WAC compilation/installation
took 79.449 seconds, and locked dependency fetching passed. See
`rust-cold-toolchain-install.log`. The superseded failed hosted run was cancelled
before starting its replacement; it is not counted as a qualification pass.
Verified toolchain cache files are saved immediately after verification rather
than only when every later build and journey succeeds.

The native CLI accepts complete version-2 signed provenance while preserving
version-1 installations. All 21 CLI tests pass with loopback access, including
download resume/corruption, atomic snapshot upgrades and protocol port leases.
Three socket tests failed under the filesystem/network sandbox, then all passed
with native loopback access. CLI clippy with `-D warnings` also passed. Version-2
publication production, signed receipt verification and hosted workflow repair
reuse remain pending; no new publication or release is claimed here.
