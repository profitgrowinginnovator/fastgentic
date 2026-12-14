# Encrypted cache and independent runtime processes

Each scoped database binding defaults to 32 encrypted envelopes for one
second; trusted service policy may bound capacity to 256 and TTL to 60 seconds,
or disable caching with a zero capacity/TTL. Neither plaintext values nor DEKs are cached. Every lookup, including a
cache hit, independently checks runtime/decrypt authority and reads the current
primary database record revision, value version and state through the existing
signed SQL provider. Changed revisions reload the envelope; missing/removed
records evict and return absence. Database errors evict and fail closed. A later
row must not regress an observed revision or change a value version under an
identical revision. Every returned value still requires a fresh Vault operation.

Notifications provide early eviction only. Duplicate, old or reordered events
cannot insert data or restore an old value. Primary revision checks reconcile
missed events without relying on an event cursor or a successful reconnect.
The configured cache TTL limits encrypted retention, not an offline stale grace.
Only fail-closed outage behavior is currently implemented; configurable stale
grace remains unimplemented. Deployments must use authoritative primary reads.
A concurrent change after a read can affect an in-flight operation; this does
not promise instantaneous revocation under partitions. Trusted identity delivery
must check expiry/revocation on every operation, independently of this cache.

Actual local qualification on 2026-12-13, exit 0:

- Two independent bindings first passed the real signed SQLite and PostgreSQL
  integrations in 246.98 seconds combined.
- Two actual independent Rust credential processes per database then passed
  the extended integrations in 254.50 seconds combined. The strengthened run
  passed in 267.67 seconds, requiring changed-value reads before any injected
  outage or explicit eviction could clear a process cache. Each child executes the
  actual native resolver/cache and real TLS Vault unwrap. Private bounded pipes
  forward only permitted scoped read statements to the parent's actual signed
  P3 worker, SQL provider, unchanged kernel and SQLite execution journal.
  The children have distinct caches and process lifetimes; this is not two
  objects advertised as two processes.
- Both processes observe value rotation and deletion with notifications omitted,
  accept duplicate/late eviction without returning old values, fail closed on an
  injected SQL transport outage, recover on a fresh read and deny a revoked
  fixture caller before SQL. Returned fixture values are checked by digest;
  plaintext and tokens are not written to the pipe or stdout. The injected
  transport outage is not a claim that PostgreSQL was physically stopped, and
  the fixture caller-revocation switch is not a production workload-login test.
- Existing real CAS/rewrap/tombstone/four-event audit tests remain enabled.
  SQLite files, the PostgreSQL table and one actual WAL segment contained
  neither fixture plaintext. Task-owned database/role cleanup remains enabled.
- Six isolated unit tests pass. Cache-specific cases cover 32-entry eviction,
  TTL expiry, authoritative checks on cache hits, removed rows and database
  outage despite a populated cache, inconsistent revision/version responses,
  and authorization before lookup. Parser fixtures in those tests do not claim
  cryptographic validity. All-target Clippy and formatting pass.

[Actual two-process integration transcript](database-cache-coherence.log).
Use the existing [SQLite](encrypted-records.md) and
[PostgreSQL](postgres-envelopes.md) fixture variables, selecting
`vault_envelopes_ -- --ignored --nocapture --test-threads=1` to run both.
The private subprocess entrypoint is ignored in default tests and is launched
only by the real integration fixture. Every child has bounded frames/deadlines,
private fixture files, kill-on-drop cleanup and an explicit successful exit check.
The extra test-only Tokio features retain the existing Cargo.lock versions.

Public adapter/CLI backend selection, production workload identity renewal,
public configuration of backend/cache policy and full backup/restore remain open.\nNative service policy accepts bounded capacity/TTL and explicitly zero stale\ngrace; nonzero offline grace is rejected.
The existing [Ed25519 regression](signed-vault-signing.md) and
[async model boundary](async-credential-boundary.md) are separately qualified.
PR-20-add-4 stays in prs. No cloud or completed release is claimed.

## Configurable encrypted retention — 2026-12-13

Native service policy now supplies versioned capacity/TTL/maximum stale settings.
Only zero stale grace is supported; nonzero grace, unknown fields/versions and
oversized bounds fail closed. Zero capacity or TTL disables caching. Defaults
remain 32 encrypted envelopes/one second; hard limits are 256/60 seconds. Each
process's actual private fixture configuration selects capacity 2, TTL 5 seconds
and stale grace 0 through the same native constructor.

[Actual SQLite/PostgreSQL/Vault transcript](configured-cache-coherence.log): both
real signed-provider integrations passed in 203.31 seconds, including two actual
independent runtime processes with this policy. All existing change/delete,
dropped/duplicate/late invalidation, injected SQL outage/recovery, caller denial,
CAS/rewrap/audit and plaintext-avoidance checks remain enabled. The outage is an
injected transport failure, not a physical PostgreSQL restart. Eight isolated
unit tests passed, covering default/reduced/maximum capacity, custom expiry,
cache disabled by either zero setting, malformed/out-of-bound policy, mandatory
primary checks and denial before key lookup. Formatting and all-target Clippy
with warnings denied passed. No default ignored integration is counted as a pass.

This is trusted native-service configuration, not yet a public CLI backend
selector or production workload renewal. Full database/Vault restore and an
optional offline stale mode remain unimplemented. The strict mode never uses a
cache hit to conceal revocation or a failed primary/key-provider check.
