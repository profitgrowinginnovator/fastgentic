# Database backend on the authenticated model wire

`database::Bindings::serve_one` serves the existing schema-1 authenticated chat
wire. Actor, full scope, profile/capability/credential grants and timeout ceilings
must agree with the carrier binding. Token/actor/tenant/request checks happen
before any database backend callback. The trusted startup profile is only an
authorization/budget ceiling; operations still refresh the actual named profile.
It is never an inline fallback. The standalone production descriptor loader and
CLI backend selector are not implemented by this entrypoint.

`Bindings::chat_reply` retains the neutral `ChatReply` effect distinction. The
transport marks a model attempt only after request construction succeeds and
immediately before executing HTTP. Identity, SQL, profile, credential and lookup
deadline failures return `Rejected`; failures after an attempted HTTP call
return `UnknownEffect`. Neither authorizes an automatic retry. The untracked
`chat` API and existing development server remain compatible.

The shared framing helper keeps loopback-only transport, constant-time token
comparison, bounded request/reply bytes, one operation per connection, two-second
framing deadlines and a validated operation deadline. An unexpectedly hung native
backend is conservatively an unknown timeout; no successful effect is invented.
The owner still bounds concurrent connections.

Actual validation on Apple Silicon macOS with Rust/Cargo 1.97.0, exit 0:

- Native SDK all-target Clippy with warnings denied.
- Twelve default tests passed: six units, four native protocol tests, one
  structured protocol and one database-carrier protocol. The carrier test uses
  actual TCP framing and genuine Rig HTTP with isolated SQL/identity callbacks.
  Eleven cases cover token/actor/tenant denial before callbacks, identity denial,
  SQL outage, absent profile, lookup/profile deadline exhaustion, live model
  changes and an actual HTTP 503 classified as an unknown effect without retry.
  Two successful model calls and one failed HTTP attempt occur. Invalid HTTP
  request construction does not mark an attempt, for normal or streaming HTTP.
- Real TLS Vault JWT/envelope credential rotation over that same authenticated
  wire into genuine Rig HTTP passed in 0.85s. Revoked identity returns a known
  denial without assertion delivery. Its SQL/identity callbacks are fixtures.
- Both existing real signed P3 worker/carrier -> native Rig -> HTTP -> SQLite
  journal integrations passed in 126.61s using freshly built CLI and adapter
  binaries. They retain live CLI-managed profile/secret change/removal, scoped
  denials, non-disclosure and durable unknown-effect/no-retry checks. These are
  compatibility regressions of the existing development backend, not a claim
  that the new database backend was used by those signed-worker fixtures.

The separate [signed database/identity qualification](model-profile-identity.md)
remains valid. A single signed-worker integration covering the complete new
database backend, production loading, key-provider routing, full restore and
remaining model modes still need implementation.

```sh
cargo clippy --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --all-targets -- -D warnings
cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --lib --test native_protocol --test structured_protocol --test database_protocol
FASTGENTIC_TEST_VAULT=/path/to/vault cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --test database_vault_protocol -- --ignored --nocapture
# Select the actual CLI, adapter, signed P3 guests and SQLite journal paths.
cargo test --locked --offline -p fastgentic-provider-contracts --test signed_model -- --ignored --nocapture --test-threads=1
```

SDK checks use `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`; root CLI/test builds
also use `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`. No dependency
version, frozen guest/kernel/host/compiler source or signed wire schema changed.

Logs: [protocols](database-carrier-protocol.log),
[Clippy](database-carrier-clippy.log), [real Vault](database-carrier-vault.log),
[signed P3 regressions](database-carrier-signed.log).
