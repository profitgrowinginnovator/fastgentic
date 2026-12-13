# Native runtime reads through signed SQL and Vault

The encrypted-record binding now resolves a value through the existing signed
SQL dispatch and native Vault unwrap/AEAD operation. Both independent runtime
read and decrypt authorities are checked before SQL; the returned row is checked
again for exact scope/name, positive record/value revisions, state, envelope
schema and byte limits. Missing rows and removed tombstones return absence with
no fallback or Vault token lookup. An untrusted row cannot select a key identity
or substitute metadata without the existing envelope checks and AEAD verification.

Plaintext and DEKs stay outside worker DTOs, SQL requests and execution journals.
The result is a zeroizing native buffer. This operation retains no plaintext or
DEK cache; SDK/TLS/internal allocations remain subject to best-effort memory
handling. Deployment code must supply current trusted identity and permissions
on every call; the caller must enforce identity expiry/refresh before invoking it.
No workload-login implementation or public CLI backend selection is inferred.

Actual local validation on 2026-12-13, exit 0:

- The stricter row decoder passed both signed SQLite and PostgreSQL integrations
  in 247.10 seconds combined, including WAL/file checks.
- The complete native read/decrypt operation then passed both integrations in
  274.01 seconds combined, including real Vault TLS, an actual signed P3 worker
  and SQL provider, unchanged kernel and separate SQLite execution journal.
  The authorized value matched the fixture, a foreign actor reached neither SQL
  nor token resolution, and a removed row reached no Vault token resolver.
  Existing rewrap/CAS/tombstone/four-event audit and persisted-plaintext checks
  remained enabled; the PostgreSQL check read one actual WAL segment.
- Four unit tests passed, including malformed/multiple rows, scope/version
  substitution, removed rows carrying ciphertext, bounds, an encryption-only
  identity denied before SQL and SQL outage with no token lookup or fallback.
- Formatting and all-target Clippy with warnings denied passed.

Run the existing [SQLite](encrypted-records.md) and
[PostgreSQL](postgres-envelopes.md) commands, selecting `vault_envelopes_` and
`--test-threads=1` to run both sequentially. They start their own disposable Vault
instances; PostgreSQL uses the explicitly selected task-owned TLS fixture.
[Actual combined result](native-runtime-values.log).

The native Rig boundary's asynchronous credential hook is qualified separately.
This does not yet select this backend in the packaged model adapter, implement
workload identity renewal, or qualify two independent runtime process caches.
Those remain acceptance gates, alongside full backup/restore. PR-20-add-4 remains
in prs; no cloud or completed release is claimed.
