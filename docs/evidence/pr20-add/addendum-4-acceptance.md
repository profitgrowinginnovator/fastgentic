# Addendum 4 acceptance review

Completed on 2026-12-13 for the stated backend scope, using disposable local
services on Apple Silicon macOS with Rust/Cargo 1.97.0 and Vault 1.20.2. The
final issuer-validation matrix passed both real database integrations in
298.35 seconds. [Final transcript](model-boundary/signed-key-final-matrix.log).

| Requirement | Implementation and actual qualification |
| --- | --- |
| Scoped encrypted values; separate ordinary configuration | AES-256-GCM through pinned ring, fresh 32-byte DEK per value encryption and fresh 96-bit nonce, canonical version-1 scope/name/value-version/state AAD, bounded records and zeroizing native buffers. Real signed SQLite and PostgreSQL providers persist ciphertext only. [Envelope checks](model-boundary/vault-envelope.md), [configuration migration](model-boundary/database-configuration.md). |
| Signed key route; signing separation | `fastgentic.envelope-key@1` has independently scoped wrap/unwrap/rewrap operations through a verified P3 component and real TLS Vault Transit. The optional native loader owns an isolated kernel without an application journal, bounded admission and private per-operation credentials. No native HTTP fallback. Existing Ed25519 signing passes its real regression. [Route record](model-boundary/signed-key-route-progress.md), [signing transcript](model-boundary/signed-key-signing-regression.log). |
| Workload authentication and revocation | Existing signed OIDC identity is checked before primary reads and key access. Fresh protected projected JWT assertions obtain narrowly scoped Vault decrypt sessions per access; no static runtime Vault token or assertion/session cache. Denial, expiry and revocation fail closed. [Workload bootstrap](model-boundary/workload-jwt.md), [SQLite](model-boundary/signed-key-sqlite.log), [PostgreSQL](model-boundary/signed-key-postgresql.log). |
| Admin/runtime separation, concurrency and audit | Distinct operation-specific admin identity permissions. Preparation happens after authentication; exact revision/value-version CAS commits metadata audit transactionally. Uncertain writes are explicit and never retried. Metadata enumeration is bounded and restricted to named grants. Real provider tests cover denials, writes, rotation, concurrent edits, tombstones and retained audit. |
| Multi-process coherence and outages | Two independent runtime processes observe value changes/deletion despite missed, duplicate and reordered hints. Encrypted-only caches have explicit TTL/capacity bounds; every hit rechecks the primary revision, identity and Vault authority. Values/DEKs are never cached; configured stale allowance defaults to and currently requires zero. [Coherence qualification](model-boundary/database-cache-coherence.md). |
| KEK/value rotation and recovery | Rewrap changes KEK version/revision while retaining value ciphertext/nonce/version. Actual secret replacement uses a fresh DEK/value version. Consistent SQLite and PostgreSQL backups plus stopped persistent Vault file-backend storage restore into fresh databases/processes, initially sealed, retaining key versions, tombstones, revisions and audit. [Cold recovery](model-boundary/cold-recovery.md), [operator procedure](../../demos/value-secrets-operations.md). |
| Managed references and cloud claims | [Separately versioned managed-reference interface](../../managed-secret-references.md); no keychain provider or silent import. Native `KeyProvider` is replaceable; no cloud KMS implementation or live cloud qualification is claimed. |
| Plaintext avoidance, TLS and boundaries | Real TLS verification, role/scope denial, AAD swaps and tampering. Scans cover fixture SQLite data, backups, diagnostics, an actual PostgreSQL table and one WAL segment. These are bounded observations, not claims about arbitrary replicas, logs or production memory. |

The owning-checkout Rust builder reproduced the previously tested component
exactly: SHA-256
`6cedf0c9f1541190287f281e6ea4ef3ab4609030fe341345710cbcaaae638f0a`.
Strict validation found 19 P3 WASI imports and no P2 imports.
[Actual build](model-boundary/signed-key-native-build.log).
All 110 original guest-source digests and existing root/SDK registry
versions/checksums remain unchanged; no kernel, compiler, host or WIT source
was edited.

Local checks: 22 value-secret and 17 contract unit tests; 31 distribution tests
passed, with six unrelated external demo/signing tests explicitly ignored in
that default run. The actual Ed25519 provider regression was run separately.
Root/provider/loader/distribution Clippy, formatting and actionlint passed.
Git history scanning passed. Root and SDK audits passed against the cached
advisory database; the root retains the four existing allowed chrono/serde
warnings. Hosted security auditing also passed on implementation head
`bbd840281f526f29208737922dfa38caa92a9cc22f730fcd2b6615d85e50d5eb`.

An earlier SQLite run failed at a later profile read with `Denied`; its transcript
is retained. Two complete reruns subsequently passed in 175.03 and 158.34 seconds,
and PostgreSQL passed in 142.53 seconds. These passes do not explain the initial
failure. The final matrix additionally checks actual issued permissions/TTL
after each issuer role update and passed both complete integrations. The initial
failure remains recorded rather than being described as a diagnosed code fix.

Packaged production descriptor/CLI loading, complete database-to-Rig model
workflows, advanced model operations and demo migration remain addendum-5 bundle
work. No stable release, live cloud deployment, Windows ACL support, Vault Raft/HA
recovery or arbitrary replica qualification is inferred from these local checks.
