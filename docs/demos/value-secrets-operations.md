# Encrypted value secrets: operator recovery plan

This describes the implemented envelope and signed SQL profiles in the model,
configuration and secrets bundle. Public CLI selection, workload-token refresh,
multi-instance cache reconciliation and an end-to-end backup restore are still
being implemented. Do not treat this plan as a qualified production deployment.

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

Deliver a short-lived Vault token through the deployment's protected identity
channel. The native provider asks its resolver for a current token on every
operation; it does not implement login or renewal. Bootstrap and renewal must
therefore be installed and tested by the deployment before production use.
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

For actual secret-value rotation, first coordinate the external credential's
validity window. Encrypt the replacement with fresh randomness, advance its value
version and commit using exact current record/value revisions. Dependent clients
must discard the old credential and reconnect. The required multi-instance
invalidation behavior remains an open acceptance gate; do not promise immediate
revocation from this storage slice. Removal commits a tombstone and an atomic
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
Restore of an older envelope with a retained KEK passes the local fixture; a full
database/Vault backup restore, replica inspection and disaster-recovery rehearsal
remain unqualified. Current file scans cover SQLite files and a PostgreSQL table
plus one WAL segment, not every possible backup, log or replica.

## Revocation, outages and compromise

Revoke compromised workload tokens and disable the affected runtime identity.
The provider fails closed on denied or missing credentials and unavailable Vault
for an uncached unwrap. TLS validation stays enabled; do not fall back to an
untrusted endpoint, root credential or plaintext local file. SQL write uncertainty
requires reconciliation against authoritative state, not automatic replay.

If the KEK or privileged Vault administration is compromised, assume the attacker
could have accessed all envelopes available to that authority. Contain access,
preserve metadata audit records and rotate both the key and affected upstream
secret values according to incident scope. Rewrapping alone does not revoke a
plaintext credential that has already escaped. Runtime identity expiry, missed
notification staleness and reconnect reconciliation must pass their independent
integration gates before this bundle can be declared complete.

Actual local tests: [Vault](../evidence/pr20-add/model-boundary/vault-envelope.md),
[signed SQLite](../evidence/pr20-add/model-boundary/encrypted-records.md),
[signed PostgreSQL and WAL](../evidence/pr20-add/model-boundary/postgres-envelopes.md).
