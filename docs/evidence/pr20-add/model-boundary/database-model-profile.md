# Database-backed named model profiles

The native `fastgentic_value_secrets::model::resolve` function uses the existing
schema-2 signed SQL configuration binding. Trusted runtime grants authorize the
actor, full scope, profile and operation before dispatch. The selected profile
is decoded into Fastgentic's existing neutral DTO and checked again, including
credential-handle authority. No Rig type or credential value enters SQL.

Each call reads the primary without a profile cache or inline fallback. A live
update returns the new model and source revision. A tenant tombstone refuses
resolution even when less-specific defaults exist. The caller supplies fresh
authenticated identity and applies the adapter's shared absolute deadline.

## Actual validation

Physical Apple Silicon macOS, Rust 1.97.0 (`2d8144b78`), Cargo 1.97.0
(`c980f4866`). All commands below exited 0:

- `cargo fmt --all -- --check`.
- `cargo test --locked --offline -p fastgentic-value-secrets --lib`: 12 passed,
  including six authority-denial cases that never dispatch SQL and a typed
  backend outage without fallback.
- `cargo clippy --locked --offline -p fastgentic-value-secrets --all-targets -- -D warnings`.
- `target/debug/fastgentic-distribution check-sources`: original frozen engine
  and guest input checks passed.
- With the existing explicitly selected signed P3 worker, SQL, SQLite journal,
  disposable TLS Vault and task-owned TLS PostgreSQL fixture:
  `cargo test --locked --offline -p fastgentic-value-secrets --test vault vault_envelopes_ -- --ignored --nocapture --test-threads=1`:
  both integrations passed in 216.49s. Six unrelated fixture entrypoints were
  filtered out; signing and OIDC were not rerun for this lookup-only change.

Both database integrations resolve actual typed model profiles at all four
precedence layers, observe the winning concurrent update, preserve source/version
and refuse a removed profile. Existing encrypted-secret CAS, two independent
runtime processes per backend, invalidation/outage behavior, schema-2 secret
history retention and ciphertext-only persisted-file/WAL scans still pass.

Raw results: [signed providers](database-model-profile-signed.log),
[unit tests](database-model-profile-unit.log),
[Clippy](database-model-profile-clippy.log).

This slice does not execute inference from the database-selected profile or
finish the packaged CLI/adapter production backend. The separate real Rig
protocol integrations retain their own results. Automatic workload identity
bootstrap/renewal, complete restore and the remaining model modes remain open.
No production data was migrated and no paid service was used.
