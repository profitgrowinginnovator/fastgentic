# PC-07 · Local record plan qualification · 20 December 2026

The owner approved nonvisual PC-07 end to end. Local branch
`pc/07-system-of-record` started from accepted PC-06
`2405f10282d47000a746d4ab582dff87fe533e70c2a89f7c72c4521a7cdc0378`.
Implementation `29445fde8952f9d3d09becc4d9799859cd50f2bdcdbc45616135adae4d8b0667`.
The independent reviewer accepted the reusable implementation at
`e3cac307ba87b30938eb68f8c07068c3995cae9892df4803d4d9a1b9cc3059c4`
and verified 12 artifact pins and ten native tests. Review identified a
client schema mismatch. Revision `5bd5859` exposes the 512-byte UTF-8
boundary and pagination range without changing legacy validation.
Independent reviewer pc07_review accepted the reusable implementation at
`309963b0e9477259e13e3349486555620263505d23d1b97e5e3dfed33f436d35`
after verifying the refreshed hashes, validator test and compatibility
rehearsals. The owner transferred legacy SQL migration to PC-15 and accepted PC-07 locally on 20 December 2026.

## Reproduction

Apple M3, 16 GiB, macOS arm64, Rust 1.97.0, Node 24.18.0. Use the
[PC-06 tool and registry procedure](PR-PC-06.md) with the qualified
wasm-tools directory also available under SDK_ROOT. The isolated
PostgreSQL builder requires the existing checksum-pinned getrandom 0.2.17
archive. The ordinary PostgreSQL build failed ABI admission because it
imported P2 interfaces. Only the isolated build qualified, with 19 public
WASI imports all at P3. No ABI change or import exemption.

Use an empty disposable PostgreSQL 16.16 instance on a loopback port with
TLS, SCRAM authentication and a dedicated fastgentic_records schema.
PG7 is an absolute path to a private directory with ca.der, password
(no trailing newline) and config.json. The config contains tenant acme,
the loopback endpoint, server_name localhost matching the certificate,
database, user and empty statements. Use synthetic identities and keys
only. The signed tests require fresh test directories, native sqlite3 and
the retained execution-store fixture pinned in the test.

```sh
export OPENSSL_NO_PKG_CONFIG=1 PKG_CONFIG=/opt/homebrew/bin/pkg-config
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 RAYON_NUM_THREADS=3
cargo build --offline --locked -p fastgentic-compiler -p fastgentic-host
export P3_DEV_ROOT="$SDK_ROOT" FASTGENTIC_P3_TARGET_DIR="$PWD/target/build7"
CARGO_TARGET_DIR="$PWD/target/build7" python3 scripts/cargo-v4.py build --offline --release --target wasm32-wasip3 -p fastgentic-records -p fastgentic-sqlite-provider --bin sor-runtime --bin validate-records --bin sqlite-provider --bin flow-runtime
python3 scripts/pr10/build-native-tls.py --postgres
export P3_DEV_ROOT="$TOOLS_ROOT"
cargo run --offline --locked -p fastgentic-compiler --example record-plan -- examples/invoice/records.json
cargo test --offline --locked -p fastgentic-records -p fastgentic-compiler -p fastgentic-sqlite-provider --lib --bin sqlite-provider
cargo test --offline --locked -p fastgentic-compiler --test records_catalog -- --ignored --nocapture --skip waiting --skip import
cargo test --offline --locked -p fastgentic-compiler --test records_catalog waiting -- --ignored --nocapture
cargo test --offline --locked -p fastgentic-kernel --test invoice --test signed_runtime
cargo test --offline --locked -p fastgentic-records --bin validate-records
# Set LEGACY_INVOICE_TEST_DB to the fresh target/pr-06/invoice-PID/sql/business.sqlite from the kernel invoice test.
cargo test --offline --locked -p fastgentic-compiler --test records_catalog import_previous_invoice -- --ignored --nocapture
cargo test --offline --locked -p fastgentic-compiler --test records_catalog imported_device_projection -- --ignored --nocapture
cargo fmt --all -- --check
cargo clippy --offline --locked -p fastgentic-records -p fastgentic-compiler -p fastgentic-sqlite-provider -p fastgentic-postgres-provider --all-targets -- -D warnings
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
cargo audit --no-fetch --file Cargo.lock
cargo audit --no-fetch --file scripts/pr10/postgres.lock
npm ci --offline --prefix sdk --no-audit
npm test --prefix sdk
```

## Results

The [test output](pc07/results.txt) includes five signed tests, the
eleven native unit tests, seven kernel regressions and 69 SDK checks.
All listed final Cargo tests passed, including four security checks and
the native/WIT boundary. All 149 guest pins match. Offline audits
retained warnings about the existing yanked Serde family in both
locks and unmaintained chrono in the workspace. The isolated lock
adds [64 crates.io entries](pc07/dependencies.json) with declared
licences. No new registry package in the workspace lock. The existing
SQLite C shim produced unused-parameter and initializer warnings.

* Three unrelated JSON plans use the shared records library. The signed
  stock tests call both providers directly. They check relation and
  uniqueness failure, a failed second insert with a reusable request ID,
  exact retries, changed payload rejection, invariant enforcement, read
  and write denial, competing updates on the last unit, typed projection,
  search, sorting, offsets, minor-unit aggregation and finalization.
  Deleted IDs cannot be reused. The immutable outbox contained one row
  for each of five committed changesets including just one race winner.
  No external subscriber is exercised.
* V2 added cost, copied price, renamed sku to code in projection and
  remained readable by V1. A dry run left V2 inaccessible. Reapplying
  succeeded. The SQLite fault test interrupted real DDL before commit,
  checked rollback then reapplied twice. This tests interruption by
  returning an error, not OS termination. Destructive plans fail closed.
* The compiled signed invoice started at V1 and waited for an independent
  review. V2 was installed. The original digest resumed and wrote a
  finalized invoice with 12345 minor units and an empty new memo.
  Independent SQLite inspection found both save and sql receipts, the
  two schema versions and one final invoice. The first test stopped one
  runnable step too early after its branch. The corrected run drove the
  remaining step and passed in 161.37 s after the schema correction. Both examples share the same
  SQLite provider. The stock provider test does not use the compiler.
* [Hashes](pc07/artifacts.sha256), [application lock](pc07/application.lock.json),
  [initial resource footprint](pc07/application.resources.json) and
  [component worlds](pc07/worlds.txt) capture the local inputs and outputs.
  Replace the process-specific fixture directory on a fresh run.
  The native host and renderer are unchanged. No browser, hosted CI,
  full workspace, installer, production data or deployment claim.

## Performance

Twenty signed small-page reads per backend measured p50/p95 of
3.96/4.12 ms on SQLite and 58.43/60.14 ms on PostgreSQL including
fresh TLS connections. Separately the [volume fixture](../../crates/compiler/tests/records/benchmark.sql)
adds 100 suppliers and 10000 rows to the single remaining item in a
rolled-back transaction. Substitute the test prefix, use instr for SQLite
and strpos for PostgreSQL, select the dedicated schema and run EXPLAIN
QUERY PLAN or EXPLAIN ANALYZE before timing the same SELECT 101 times.
Discard one warm-up. [Plans and sorted samples](pc07/benchmark.json)
show both using the generated composite index. The original duplicate
ID ordering used a temporary SQLite sort. The corrected plan avoids it.
The SQLite CLI user plus system CPU p50/p95 was 7/8 microseconds.
PostgreSQL psql elapsed time was 115/252 microseconds. These clocks
and workloads differ. No service throughput or peak RSS was measured.
The first seed reused an existing SKU and rolled back as expected.
The fixture now uses a distinct prefix.

## Scope and rollback

See [ADR 0057](../adr/0057-record-plans.md) and the
[migration ledger](../../prs/MIGRATION-MATRIX.md#pc-07--portable-record-plans).
The grant is pinned per operation. A new operator-approved plan needs
registry and grant updates with no gateway or frontend code. There is
no automatic grant issuance. Preserve old applications and switch new
starts back to them without dropping additive columns. The local
qualified guests require PC-17 registry and release qualification.

The [file ledger](pc07/legacy.tsv) identifies 167 standalone SQL files
and 133 possible embedded SQL or setup callers using tracked sources
and PC-00 reference data. No old runtime was removed. Private actor
scoping cannot substitute for shared matters, conditional uniqueness
or status-audit triggers. Historical principal mappings require review
before import. Existing examples remain pinned until [PC-15](../../prs/done/PC-15-small-examples.md)
proves parity, data preservation and rollback for the legacy migration.
Only the owner column changed in the ledger after independent review.
PC-08 and PC-09 meet their prerequisites and require separate start approval.

## Legacy rehearsals

The invoice import reads only the synthetic database from the kernel
regression. The test requires the expected fixture rows before importing.
Two passes returned a single supplier and one invoice with the original
total of 21. The old database SHA-256 was unchanged. The device test
loaded the original embedded React seed in memory, used the existing
network lookup, then matched all three fields against the
[device record plan](../../examples/network/records.json) through the
signed SQLite provider. Neither rehearsal changes active applications.
Do not infer shared ownership from these private test identities.

For stock21379 the final denial test also attempted writes with another
actor, another tenant and an omitted operation grant. None could delete
the record. The volume and outbox inspection used stock8997 with the
same provider digests before extending the denial matrix.

The ad hoc zsh logging wrapper assigned the reserved variable status after
Cargo returned. This caused a wrapper error. The Cargo summaries in
results.txt and the independent SQLite inspection above confirm completion.
