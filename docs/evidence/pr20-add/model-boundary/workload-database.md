# Signed database reads with fresh workload authentication

`records::StoreBinding::resolve_with_workload_identity` connects the existing
signed identity, primary revision and ciphertext-cache path to fresh Vault JWT
login. Native grants are checked before identity dispatch. Identity is checked
before SQL and its lease is checked before and after login and before return.
Missing/tombstoned records and SQL outages do not request an assertion. Envelope
key identity is checked before assertion delivery. There is no static runtime
Vault token, plaintext/DEK cache, stale fallback or automatic effect retry.

Existing synchronous token-delivery APIs remain supported through the same
implementation. Deployment code supplies the trusted signed dispatches and a
fresh assertion callback and bounds the whole future with its operation deadline.
Issuer setup, production assertion delivery and CLI/adapter backend selection
are still separate integration work. This does not implement a cloud KMS or
complete database/Vault disaster recovery.

Actual validation on Apple Silicon macOS with Rust/Cargo 1.97.0:

- Fourteen library tests passed, exit 0, including identity/actor denial,
  missing/tombstoned records and backend outage before assertion lookup.
- All-target Clippy with warnings denied passed, exit 0.
- Real signed P3 SQLite worker/provider, SQLite execution journal, unchanged
  signed identity provider and disposable TLS Vault JWT/OIDC: passed, exit 0,
  131.64 seconds.
- Real signed P3 PostgreSQL provider with the same identity/JWT flow and the
  task-owned TLS PostgreSQL VM: passed, exit 0, 107.70 seconds.

Both integrations read warmed ciphertext twice with fresh assertion delivery,
deny expired/revoked identity before SQL/assertion delivery, and preserve the
existing CAS, rotation, tombstone, audit, two-process invalidation/outage and
configuration-migration checks. PostgreSQL scans include the actual table and
one WAL segment. Fixture bootstrap uses disposable administrative credentials;
the new runtime read receives only its signed identity route and JWT callback.

Commands used `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`,
`CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0` to keep development
builds within local disk limits. These are not release build measurements:

```sh
cargo test --locked --offline -p fastgentic-value-secrets --lib
cargo clippy --locked --offline -p fastgentic-value-secrets --all-targets -- -D warnings
# Set the actual Vault, signed P3 worker/identity/SQL/journal paths first.
cargo test --locked --offline -p fastgentic-value-secrets --test vault \
  workload_identity_decrypts_real_signed_database_without_static_runtime_token \
  -- --ignored --nocapture --test-threads=1
# Additionally select the task-owned TLS PostgreSQL SSH config/provider.
cargo test --locked --offline -p fastgentic-value-secrets --test vault \
  workload_identity_decrypts_real_signed_postgresql_without_static_runtime_token \
  -- --ignored --nocapture --test-threads=1
```

Logs: [unit](workload-database-unit.log), [Clippy](workload-database-clippy.log),
[signed SQLite](workload-database-sqlite.log),
[signed PostgreSQL](workload-database-postgresql.log).
