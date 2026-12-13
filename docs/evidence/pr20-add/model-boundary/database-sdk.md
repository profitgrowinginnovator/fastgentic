# Native database-backed Rig composition

The native SDK `database::Bindings::chat` composes the signed-route configuration
and value-secret APIs with genuine Rig inference. Operator-owned bindings supply
independent configuration/model/value/decryption grants, an endpoint registry,
signed SQL/identity callbacks and fresh JWT assertion delivery. These bindings
are not deserialized from a worker request.

Each call authenticates and reads the selected named profile from the primary,
checks endpoint/provider/credential policy, then resolves only its authorized
credential using fresh identity, primary revision and Vault JWT login. Profile
lookup, credential delivery and inference share one absolute deadline. A shorter
resolved profile timeout includes lookup time already spent. There is no cached
profile, inline fallback or automatic inference retry.

Anonymous OpenAI-compatible profiles now omit the credential header. An empty
value for a configured credential fails before HTTP instead of becoming an
anonymous request. The native adapter's own credential string uses best-effort
zeroization on drop/cancellation; Rig/HTTP/allocator copies are outside that
guarantee. Credentials remain outside model DTOs and prompts.

## Actual validation

Rust/Cargo 1.97.0, Apple Silicon macOS, exit 0:

- Native SDK all-target Clippy with warnings denied.
- Eleven default tests: five units (including actual incremental Rig stream
  transport), four native protocol tests, one structured protocol and one
  database-composition protocol. The latter makes two genuine Rig HTTP calls,
  observes a changed profile, and denies identity/outage/missing-profile and
  exhausted lookup/profile deadlines before inference. Its SQL/identity
  callbacks are isolated fixtures, not claimed signed database dispatches.
- Additional real TLS Vault 1.20.2 JWT/envelope plus genuine Rig HTTP test:
  passed in 0.94s. Two independently encrypted credentials are read at successive
  revisions and appear only in their actual HTTP authorization headers. The
  second request uses the replacement credential without restarting the adapter.
  Denied identity stops assertion delivery and inference. This composition test
  also uses fixture SQL/identity callbacks; it does not replace the separate
  [real signed SQLite/PostgreSQL and identity tests](model-profile-identity.md).
- Default root value-secret library: fourteen tests and all-target Clippy pass.
- Source/digest gate and workflow actionlint pass.
- Cargo audits pass. Root audit retains its four existing allowed warnings:
  unmaintained chrono and the three pinned yanked serde packages. SDK audit
  reports no advisory warnings. No audit exception was added.

```sh
cargo clippy --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --all-targets -- -D warnings
cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --lib --test native_protocol --test structured_protocol --test database_protocol
FASTGENTIC_TEST_VAULT=/path/to/vault cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --test database_vault_protocol -- --ignored --nocapture
```

SDK commands use `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`; root development
checks additionally use `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`.
The Linux/macOS SDK workflow includes the deterministic database composition.
The real Vault test is explicitly opt-in; it is not reported as a hosted pass.

All 481 existing root and 294 existing SDK package name/version/source/checksum
records are retained. The SDK adds the native value-secret library and test-only
tempfile. Native value-secret feature `native-sdk-tls` selects the AWS-LC backend
already used by Rig, avoiding ambiguous dual-backend process initialization.
It adds five optional lockfile packages to the root graph; the default kernel
dependency tree contains no AWS-LC. Default workspace/P3 features and the frozen
guest/kernel/host/compiler sources remain unchanged.

Production standalone-adapter/CLI backend loading, a single signed-worker test
covering this entire composition, automatic issuer delivery, packaging/notices,
remaining model modes and demo migration remain open. This SDK slice is not a
claim that addenda 2–5 or the next release are complete.

Logs: [protocols](database-sdk-protocol.log), [Clippy](database-sdk-clippy.log),
[real Vault](database-sdk-vault.log), [root audit](database-sdk-root-audit.log),
[SDK audit](database-sdk-audit.log).
