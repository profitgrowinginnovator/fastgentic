# Signed identity for database model profiles

`value_secrets::model::resolve_with_identity` checks native actor, full scope,
profile/capability and configuration-key grants before calling the existing
signed identity provider. An exact domain-separated permission binds project,
environment, application, tenant, configuration key and profile name. A value
secret read permission cannot authorize a model-profile read. Identity expiry
is checked before SQL and before returning the resolved profile.

The original trusted-grant `resolve` API remains available. Neither API caches
profiles or falls back after removal/outage. Callback implementations are trusted
deployment dispatches; worker-supplied identity projections are not acceptable.

Actual validation: Rust/Cargo 1.97.0 on Apple Silicon macOS, exit 0:

- Fourteen library tests, including six denials before identity/SQL and wrong
  actor, tenant, permission domain, expired projection and unknown field cases.
- All-target Clippy with `-D warnings`.
- Both real signed SQLite/PostgreSQL + signed worker + SQLite journal + unchanged
  signed OIDC + real TLS Vault JWT integrations passed in 232.00 seconds. Each
  resolves all four configuration precedence layers with a real signed identity
  check and verifies the same profile/source as the existing database resolver.
  Revoked identity denies model configuration SQL, secret SQL and workload
  assertion delivery. Existing secret rotation, audit, two-process invalidation,
  outage, expiry and schema-migration checks remain exercised.

Commands use the same actual artifact/VM selections as
[workload database qualification](workload-database.md). With those selected:

```sh
cargo test --locked --offline -p fastgentic-value-secrets --lib
cargo clippy --locked --offline -p fastgentic-value-secrets --all-targets -- -D warnings
cargo test --locked --offline -p fastgentic-value-secrets --test vault \
  workload_identity_decrypts_real_signed_ -- --ignored --nocapture --test-threads=1
```

Development flags: `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`,
`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`.
This does not complete packaged production adapter/CLI selection or qualify
inference from these real signed database fixtures.

Logs: [unit](model-profile-identity-unit.log),
[Clippy](model-profile-identity-clippy.log),
[real signed databases](model-profile-identity-databases.log).
