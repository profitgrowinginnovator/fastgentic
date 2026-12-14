# Encrypted value secrets: operator recovery plan

This describes the implemented envelope and signed SQL profiles in the model,
configuration and secrets bundle. Real two-process SQLite/PostgreSQL cache
coherence and signed OIDC expiry/revocation are qualified. Public CLI backend
selection and packaged production deployment remain in progress.
Cold SQLite/PostgreSQL and persistent Vault file-backend restore are qualified
in disposable local fixtures. Production deployment qualification remains open.

## Bootstrap and authority

Provision an isolated SQL binding for one project, environment, application and
tenant. Install its versioned statements through the existing signed SQL migration
mechanism. Keep ordinary configuration in its separate configuration namespace.
Database rows and execution requests carry ciphertext envelopes, never plaintext
values, DEKs or Vault tokens. Database access still needs its own scoped identity.

Create a dedicated non-exportable, derived, non-convergent Vault Transit
`aes256-gcm96` key. Permit only the required key metadata and encrypt, decrypt or
rewrap paths for each service role. The existing non-exportable Ed25519 signing
key and its policies remain separate. Never substitute the signing key for the
envelope key or grant a worker access to the native credential directory.

Deliver identity through the deployment's protected channel. The native provider
supports either a current short-lived Vault token per operation or, for reads,
`open_with_workload` with a freshly delivered signed JWT. The latter checks the
native grant and envelope before requesting the assertion, logs into an explicit
Vault JWT mount/role, and unwraps using that short-lived session. Vault must bind
the trusted issuer, audience, subject and narrowly scoped key policy. A secret
reference does not configure or authorize those policies.

Workload reads reauthenticate each time; no assertion or session cache is kept.
Lease duration is bounded by the operator's maximum (at most one hour), measured
conservatively from login start. Expired sessions fail closed. Revocation remains
enforced by Vault on unwrap. Signature/subject refusal, revocation, expiry and
fresh-assertion reauthentication pass against real disposable TLS Vault; see the
[workload qualification](../evidence/pr20-add/model-boundary/workload-jwt.md).
On Unix, `workload::ProjectedAssertion` can read an operator-projected private JWT
file afresh for each login. It supports atomic file replacement or symlink
rotation inside its bound root, rejects unsafe permissions and escapes, and
fails closed when a replacement is missing or malformed. Configure the issuer
and projection outside Fastgentic; this reader does not mint or renew assertions.
Windows ACL delivery and packaged CLI/adapter selection remain unqualified.
The disposable test's dev root token is fixture setup only. Do not use a Vault
dev server or root token for an application deployment.

## Two distinct rotations

For a KEK rotation, retain the old Vault key versions, create the next key version
and use the separately authorized rewrap operation. For each row, read its current
record revision, rewrap the DEK and commit with exact revision comparison. A
conflict means reread and reconcile; an uncertain outcome means inspect the
authoritative row and audit sequence before attempting another mutation. Rewrap
advances the record revision while preserving value version, nonce, ciphertext
and authenticated metadata. Record progress by row and committed revision so a
stopped migration can resume without assuming every row changed.

With the optional `signed-key-route` feature, trusted native deployment code can
construct `KeyRoute::from_signed_provider` from trust roots, the signed
envelope-key artifact/release, `SignedKeyBinding` and the Vault CA. Attach it with
`VaultTransit::with_key_route`. Use only the isolated loader: application workers
and durable effect journals must never carry raw data keys or these credentials.
The loader mounts a private, read-only credential slot for one bounded operation
at a time and cancels/cleans up on drop. Failure cannot select native HTTP as a
fallback. The signed binding must explicitly grant each key, record and operation.

Secret administration uses independent add/update/remove/list identity
permissions. `records::StoreBinding::mutate_with_identity` authorizes before
preparing encryption, applies transactional revision checks, and distinguishes
an applied receipt, CAS conflict, known rejection and uncertain write.
`list_with_identity` returns bounded metadata pages for explicitly granted names.
Neither administrator permission nor a secret reference grants runtime unwrap.
The separately versioned [managed-store reference interface](../managed-secret-references.md)
does not imply an implemented keychain provider. Such references cannot be
silently imported into the database or substituted for these named value secrets.

For actual secret-value rotation, first coordinate the external credential's
validity window. Encrypt the replacement with fresh randomness, advance its value
version and commit using exact current record/value revisions. Dependent clients
must discard the old credential and reconnect. The required multi-instance
invalidation behavior is qualified with two independent runtime processes and
dropped/duplicate events: every read checks the primary revision, even on a
cache hit. Network partitions fail closed; do not promise immediate revocation
at an already-connected external service. Removal commits a tombstone and an atomic
metadata audit event rather than erasing the revision history.

## Backup, restore and key retention

Back up the ciphertext database, its schema/migration identity and audit history
using the database's supported consistent snapshot procedure. Protect database
credentials, WAL archives and backup access independently. Preserve the matching
Vault state/key versions through Vault's supported recovery mechanism under
separate administrative control. A database-only backup cannot decrypt itself.
Do not put Vault credentials or recovered plaintext beside the database backup.

Restore first into an isolated namespace with network and identity restrictions.
Verify signed component digests and migration versions before opening records.
Reconcile the restored record revisions, tombstones and audit cursor; discard all
previous runtime caches. Test authorized decryption of synthetic records using
every retained key version needed by that backup and reject cross-scope copies.
Check that an old restored credential has not been revoked at its upstream
service before enabling clients. Preserve the original backup for rollback.

Do not increase Vault minimum decryption versions or destroy old keys until all
live rows and retained backups have been inventoried and their recovery verified.
The [cold recovery rehearsal](../evidence/pr20-add/model-boundary/cold-recovery.md)
now restores actual SQLite and PostgreSQL snapshots plus initialized persistent
Vault file-backend state into fresh locations/processes. It verifies retained
KEK versions, sealed/unseal behavior, decrypt-only authority, revisions,
tombstones, audit and revocation. Production Raft/HA recovery, replica inspection
and recovery timing targets remain open. File scans cover these backups,
SQLite files and an actual PostgreSQL table/WAL segment; other logs and replicas
require their own inspection.

## Encrypted cache policy

Native credential-service deployment code can deserialize the versioned
`records::CachePolicy` and pass it to `StoreBinding::with_cache_policy`. Workers
cannot set this policy in their operation JSON. The default is:

```json
{"schema_version":1,"capacity":32,"ttl_ms":1000,"max_stale_ms":0}
```

Capacity is bounded to 256 encrypted envelopes and TTL to 60,000 milliseconds.
Zero capacity or TTL disables caching. Values and DEKs are not cached. Every
access still requires current identity, an authoritative primary revision and
fresh Vault unwrap, regardless of cache limits. Outages evict and fail closed;
`max_stale_ms` currently must be zero. A nonzero offline grace, oversized bounds,
unknown policy version or unknown field is rejected rather than weakening
revocation. This is a native service setting; public CLI backend selection is
still pending.

## Revocation, outages and compromise

Native runtime integrations can use
`records::StoreBinding::resolve_with_workload_identity` to combine signed identity
checks, current database revisions and fresh Vault JWT login in one read. Supply
the signed identity/SQL routes, the explicit JWT mount/role and a fresh assertion
callback; bound the complete future with the operation deadline. This path stores
no runtime Vault token and requests no assertion for denied, absent or removed
records. [SQLite and PostgreSQL qualification](../evidence/pr20-add/model-boundary/workload-database.md)
includes real TLS Vault JWT/OIDC. Production issuer delivery and packaged
CLI/model backend selection still need their own integration.

Revoke compromised workload tokens and disable the affected runtime identity.
The provider fails closed on denied or missing credentials and unavailable Vault
for an uncached unwrap. TLS validation stays enabled; do not fall back to an
untrusted endpoint, root credential or plaintext local file. SQL write uncertainty
requires reconciliation against authoritative state, not automatic replay.

If the KEK or privileged Vault administration is compromised, assume the attacker
could have accessed all envelopes available to that authority. Contain access,
preserve metadata audit records and rotate both the key and affected upstream
secret values according to incident scope. Rewrapping alone does not revoke a
plaintext credential that has already escaped. The signed OIDC fixture checks expiry, refreshed private token delivery and
actual Vault-session revocation before SQL/key lookup. Two independent runtime
processes exercise missed/duplicate/late notifications and authoritative
reconciliation. Automatic production identity delivery and production recovery
qualification remain separate acceptance work.

Actual local tests: [Vault](../evidence/pr20-add/model-boundary/vault-envelope.md),
[signed SQLite](../evidence/pr20-add/model-boundary/encrypted-records.md),
[signed PostgreSQL and WAL](../evidence/pr20-add/model-boundary/postgres-envelopes.md).
