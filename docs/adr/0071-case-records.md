# 0071 · Scoped case records and conditional uniqueness

Proposed for independent review. Existing actor-private plans keep their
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
