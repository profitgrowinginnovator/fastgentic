# Cold database and persistent Vault recovery

Actual local qualification on 2026-12-13, Apple Silicon macOS, native
Rust/Cargo 1.97.0 and Vault 1.20.2. Both explicit opt-in tests exited 0:

| Database | Actual backup/restore | Duration |
| --- | --- | --- |
| Real signed P3 SQLite | SQLite `VACUUM INTO` consistent snapshot, copied into a fresh private directory and read through a new signed-provider kernel | 77.48s |
| Real signed P3 PostgreSQL/TLS in the existing task-owned VM | Native `pg_dump` logical snapshot; original fixture database/role removed; native `psql` restore into a separately provisioned database/role; reads through a new signed-provider kernel | 42.55s |

These fixtures use initialized, persistent Vault **file-backend** storage.
A temporary dev instance generates local TLS certificates and then exits;
the key-management instances run without dev mode. The test initializes and
unseals the source, creates a non-exportable derived Transit encryption key,
retains KEK versions 1 and 2, and stores scoped encrypted records through the
actual signed SQL provider. The source Vault process stops before its physical
storage backup. A new Vault process starts from a separate restored directory,
proves `initialized: true` and `sealed: true`, and requires the retained unseal
share before use. TLS files and the unseal share remain outside that backup.
No Transit plaintext key export or live-directory copy is used.

After recovery, both fixtures verify:

- Records wrapped under both KEK versions decrypt using a separately issued
  decrypt-only Vault token. That token still cannot encrypt after restore.
- Value versions, record revisions, tombstones and all four audit entries
  survive. A stale pre-backup writer produces no mutation or new audit entry.
- A foreign tenant is rejected before credential lookup. Revoking the recovered
  runtime token denies the next unwrap.
- Fresh `StoreBinding` and kernel instances carry no pre-backup value/DEK cache.
- Backup/restored files contain none of the synthetic plaintext values. SQLite
  integrity/schema checks pass. PostgreSQL independently checks row/audit/schema
  counts and scans the actual table plus one actual WAL segment for plaintext.

New directories use mode 0700 and native-created backup/config files use 0600.
The snapshots contain ciphertext and encrypted Vault state. Test root credentials,
unseal material and runtime tokens remain native and are omitted from arguments,
logs and ordinary application configuration. Only disposable fixture databases
and processes are removed. The original repository, live applications and
production resources are untouched.

Each test has a five-minute outer deadline; HTTP readiness/requests, SSH and
remote database commands also have explicit bounds. Child guards terminate and
reap owned Vault processes on failure. Native builds use `CARGO_INCREMENTAL=0`,
`CARGO_BUILD_JOBS=2`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`.
All-target value-secret Clippy with warnings denied and formatting pass.

```sh
# Supply the actual Vault and previously qualified signed provider artifacts.
export FASTGENTIC_TEST_VAULT=/path/to/vault
export FASTGENTIC_SQL_STORE_WASM=/path/to/sqlite-provider.wasm
export FASTGENTIC_SQL_POSTGRES_WASM=/path/to/fastgentic-postgres-provider.wasm
export FASTGENTIC_TEST_PG_SSH_CONFIG=/path/to/task-owned/enterprise/ssh.config
cargo test --locked --offline -p fastgentic-value-secrets --test vault sqlite_and_persistent_vault_restore_into_a_fresh_sealed_process -- --ignored --nocapture
cargo test --locked --offline -p fastgentic-value-secrets --test vault postgresql_and_persistent_vault_restore_into_a_fresh_sealed_process -- --ignored --nocapture
```

Logs: [SQLite](cold-recovery-sqlite.log), [PostgreSQL](cold-recovery-postgres.log),
[Clippy](cold-recovery-clippy.log). Both tests remain ignored by default because
their actual service/artifact prerequisites are mandatory, not mocked.

This qualifies the stated isolated file-backend recovery procedure and two real
database snapshots. It does not qualify Vault Raft snapshots, HA/failover,
arbitrary replicas/logs, cloud backup services, disaster recovery timing targets
or production custody/approval procedures. The fixture uses a single unseal share
for disposable local state; production recovery authority must use the operator's
approved threshold/custody policy. Subsequent signed key-provider and backend
identity checks are recorded in the [addendum-4 acceptance review](../addendum-4-acceptance.md).
