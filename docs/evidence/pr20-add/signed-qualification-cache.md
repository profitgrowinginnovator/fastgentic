# Signed qualification cache implementation

The Rust implementation preserves the original build commit, full source hash,
build input hash and actual per-demo file inventory in an immutable version-2
`SOURCE-INPUTS.json`. Publication records its own source independently. Existing
version-1 public metadata remains supported.

Each real journey can emit bounded, non-secret qualification metadata after its
owned processes stop. A separate release-environment step seals the complete
catalog with the existing raw Ed25519 release identity. A reusable receipt binds
the original runtime, manifest, native platform, qualification source and actual
Node/Ollama/Chromium resource bytes. Receipts expire after seven days; reuse
preserves the original signature and timestamps. Changed assertions require a
fresh journey even when the runtime build remains reusable. Missing or invalid
signed build provenance requires a fresh build. No cache lookup grants a pass.

The reusable workflows upload fresh build products before browser qualification,
qualify the five catalog journeys independently, then cache the signed products
before publication. Compiler artifacts are also retained after failures. Cases,
private factory sources, credentials and signing keys are excluded. Main-branch
native, CodeQL, signing, production and source-unavailable public smoke gates
remain required.

Local validation on 2026-12-12, all exit status 0:

- `cargo test --locked -p fastgentic-distribution`: 25 passed, five unit tests
  explicitly ignored; the two external integration tests remain ignored by default.
- `cargo clippy --locked -p fastgentic-distribution --all-targets -- -D warnings`.
- Actionlint 1.7.7 on the four affected release/qualification workflows.
- Explicit native Minisign regression: throwaway keys, raw metadata verification,
  rejection of prehashed metadata, tampering and the wrong release identity.
- Explicit actual browser/model tool inventory regression: stable digest over the
  installed Node, pinned Ollama and Chromium resources, 13.68 seconds.
- Explicit stream inspection of the actual locally built House Buying package:
  passed, 8.39 seconds, including SemVer `+` licence paths.
- Real Git/Ed25519 isolated metadata regression: publisher-only commit reuse keeps
  the original build; changed tools, expiry, assertion recipes, signatures,
  runtime bytes and runtime source cannot inherit a qualification pass.
- The same real Git/Ed25519 fixture exercises fresh receipt sealing, exact
  signature/timestamp preservation on reuse and failure before signing a failed
  journey. A rejected candidate preserves the previous complete signed collection.

The metadata regression is an isolated fixture, not a model journey. Actual
hosted version-2 signing, repair/reuse and fresh receipt-mode browser acceptance
are still pending. Six-platform native installer success does not qualify the
six prepared website targets. ADR 0029 remains in progress.

The follow-up tool identity includes the complete isolated Ollama installation,
including its delegated `llama-server` and dynamic inference libraries. A fixture
changes a library while leaving the front binary unchanged and confirms the
identity changes; an escaping runtime symlink is rejected. The actual installed
Node/Chromium/full Ollama inventory remains stable across two measurements
(explicit test passed, 9.20 seconds). The default maintainer suite now has 27
passing tests with the same five unit/tool and two external integration ignores;
Clippy with warnings denied passes. Hosted reuse is still pending.

Production-image assertions and isolated-runner admission are also separate from
website inputs. Repairs to those two maintainer modules change full source
identity and must pass their own production gate, but do not change website build
or journey identity. A real Git regression checks this separation. Fingerprint
policy changes themselves still invalidate identities conservatively; none of
these exclusions permits skipping the separate final-main production checks.
