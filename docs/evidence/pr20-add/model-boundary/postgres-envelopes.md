# Real signed PostgreSQL and WAL qualification

The optional encrypted-record profile now supplies PostgreSQL statements for the
existing signed SQL provider, alongside its SQLite statements. It uses the
existing schema epoch/migration mechanism, full-scope table constraints, separate
value/record revisions, a distinct immutable-value rewrap statement and atomic
trigger-based audit metadata. No kernel, compiler, host, WIT or existing provider
source was changed.

Actual test on 2026-12-12 passed, exit 0, 85.33 seconds. It used a real disposable
TLS Vault instance, the actual signed P3 PostgreSQL provider, signed worker,
unchanged kernel, task-owned TLS PostgreSQL VM and separate real SQLite execution
journal. It checked migration, duplicate add, encrypted roundtrip, KEK rewrap,
rejection of nonce changes under rewrap authority, concurrent CAS with one winner,
tombstone removal and exactly four committed audit events. Independent reads
confirmed final revision 4/value version 3/removed, then scanned the table file and
one actual PostgreSQL WAL segment: neither fixture plaintext appeared. Independent
post-test queries found zero remaining fg_values databases and roles.

The fast native schema stage caught invalid audit-function quoting/terminator
(SQLSTATE 42601); corrected schema compilation passed in 0.27 seconds. The first
signed attempts also used the smaller config-fixture fuel budget and returned an
unknown effect. A separate real signed read-only probe isolated Exhausted. Using
the already qualified PR-10 PostgreSQL profile's 600 million fuel/60-second
limits made that probe pass in 22.53 seconds, then the complete test passed.
SQLite retains 200 million/40 seconds. No production limits were relaxed and no
uncertain mutation was replayed: each attempt used a separate disposable DB/role.

```sh
FASTGENTIC_TEST_VAULT=/path/to/vault \
FASTGENTIC_TEST_PG_SSH_CONFIG=/path/to/task-owned/enterprise/ssh.config \
FASTGENTIC_SQL_POSTGRES_WASM=/path/to/actual/postgres-provider.wasm \
FASTGENTIC_MODEL_GUESTS=/path/to/actual/p3/worker-directory \
FASTGENTIC_CONFIG_STORE_WASM=/path/to/actual/sqlite-infrastructure.wasm \
cargo test --locked --offline -p fastgentic-value-secrets --test vault \
  vault_envelopes_use_real_signed_postgresql_and_wal -- --ignored --nocapture
```

The native schema and signed read-only probes are separate opt-in tests so a
small SQL or transport repair can be checked before the larger integration.
Fixture requests, responses and errors are bounded; server diagnostics stay in
private files. Generated passwords enter neither command arguments nor output.
Only successfully created random fixture resources are removed.

This does not yet implement a production credential service, managed identity
refresh, cloud KMS, backup/replica qualification or two-process invalidation.
The unchanged [signed Ed25519 regression](signed-vault-signing.md) now passes.
Full runtime/CLI integration remains open.
No paid service or production credential was needed. PR-20-add-4 remains in prs.
