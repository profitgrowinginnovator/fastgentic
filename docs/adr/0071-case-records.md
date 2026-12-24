# 0071 · Scoped case records and conditional uniqueness

Reviewed for PC-15.5 at [39db5e23](../evidence/PR-PC-15.5.md#native-candidate).

Existing actor-private plans keep their
serialized form, grants and schema hashes. A new namespace may opt into
`shared_cases: true` on every schema version. Mixing modes is invalid.
The provider stores the case identifier in the partition column alongside
the authenticated tenant. Switching a private namespace to case mode
requires a separate scoped migration and reconciliation.

For a shared operation the caller supplies a bounded case_id. The signed
plan, exact operation including its projection and the chosen case must be
authorized together. Require both sql:plan and sql:case grants in the guest
and provider. Issue grants only through trusted operator policy. The tenant
comes from the authenticated context. A read grant for one case and write
grant for another cannot be recombined. Revocation denies subsequent reads
and mutations. Keep the actual actor on each committed outbox record and
in the idempotency fingerprint. Cross-tenant access remains forbidden.

An entity can add up to eight named unique_keys. Each key combines one to
four fields in the same partition. An optional active field must be boolean.
Only rows with the flag set participate in that key. Bind approved transitions
to the reviewed plan and restrict who can change the flag. Never interpolate
predicate text. Migration rejects uniqueness violations and changes to an
existing key. Restore a matching schema and application together on rollback.

When adding a key to an existing entity, earlier writers omit new fields.
The generated boolean column is non-null and defaults to false. Historical
rows and inserts from pinned writers are inactive unless explicitly
backfilled. Do not rely on such a flag to reserve historical resources.
For an already active population use an existing authoritative field or
freeze writes and rehearse the reviewed import before enabling the key.

### Delegation lifetime

Use a signed identity verifier for mutable case membership. The resident
host obtains a fresh projection on every dispatch. The configured identity
is the maximum authority. A verifier may narrow its scopes or lifetime.
Removal of a case scope leaves unrelated grants valid. An expired identity
also denies named dispatch and discovery, including operator access.
Use the earliest applicable identity, verifier and service deadlines.
The operator must rotate the underlying identity assertion or active
session when changing membership. A static fixture without a verifier
retains its configured grants until expiry, revocation or replacement.
