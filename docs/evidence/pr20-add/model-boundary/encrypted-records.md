# Ciphertext through the existing signed SQL provider

The native envelope slice now builds versioned ciphertext-only requests for the
existing SQL capability. An operator installs an optional binding and migration
for a new isolated database scoped to one exact project/environment/application/
tenant. Scope identifiers are validated before generating SQL constraints. No
existing production database is migrated or replaced.

The profile uses the existing SQLite SQL provider and migration digest/version
checks. Record revisions differ from secret-value versions. Add requires absence;
updates/removal require exact current revisions, and removals keep tombstones.
A separate values_rewrap SQL capability advances only the record revision. Its
SQL predicate preserves value ciphertext, nonce, algorithm and metadata even when
a caller bypasses the native request builder. Rewrap authority cannot perform a
value update. Audit/invalidation metadata is inserted by database triggers in the same
transaction, so a failed CAS produces no audit event. Event reads are bounded and
contain metadata only. Plaintext, native credentials and DEKs never enter SQL
requests or execution journals; envelopes contain ciphertext and wrapped DEKs.

Actual signed P3/Vault/SQLite integration on 2026-12-12 passed, exit 0, 110.39
seconds. It used the real TLS Vault service, a signed P3 worker, actual signed
SQLite SQL provider, unchanged kernel and a separate real SQLite execution
journal. It verified migration, encrypted roundtrip through storage, duplicate
add, two concurrent same-version edits with one winner, tombstone removal and
exactly three committed audit events. A subsequent extended real run passed in
108.73 seconds, adding KEK rewrap as a fourth committed event while rejecting
a nonce-changing request without an event. Independent file scans found neither
fictional secret value in persisted business or execution-journal files.

```sh
FASTGENTIC_TEST_VAULT=/path/to/vault \
FASTGENTIC_SQL_STORE_WASM=/path/to/actual/sqlite-provider.wasm \
FASTGENTIC_MODEL_GUESTS=/path/to/actual/p3/worker-directory \
FASTGENTIC_CONFIG_STORE_WASM=/path/to/actual/sqlite-infrastructure.wasm \
cargo test --locked --offline -p fastgentic-value-secrets --test vault \
  vault_envelopes_persist_only_ciphertext -- --ignored --nocapture
```

Formatting and all-target Clippy with warnings denied passed. The new local
package's test-only kernel/SQLite/signature dependencies retain existing pinned
versions. Frozen kernel/host/compiler/contracts/WIT sources remain untouched.

This is a concrete SQL request/profile slice, not an externally deployed secret
service or production CLI backend. The execution journal uses the existing
required DELETE mode; this result does not establish WAL/replica/backup coverage.
[Real signed PostgreSQL/WAL qualification](postgres-envelopes.md) now passes.
Still open: protected runtime transport and native
resolver integration, metadata enumeration, two-process event
loss/reordering/cache reconciliation, restore and workload-token bootstrap/expiry.
All addendum briefs remain open until their own acceptance passes.
