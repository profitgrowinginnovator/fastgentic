# Value-secret authority and record versions

Provider-neutral contracts separate value-secret administrative grants from
runtime handle grants. Neither grants Ed25519 signing operations. Runtime checks
compare actor, all four scope fields and the named handle on every call. A revoked
handle cannot inherit an earlier authorization. This does not implement a cache.

The metadata transition checks authorization before the record, requires absence
for add and an exact version for update/remove, retains versioned tombstones and
rejects overflow. Recreating uses update against the tombstone version. A backend
must check and persist value/ciphertext inside one exclusive transaction; this
pure function alone does not establish concurrent storage safety.

List metadata has no value or ciphertext field and rejects unknown fields.
Canonical authenticated data binds domain/version, project, environment,
application, tenant, name, record version and tombstone state. This is not
encryption or Vault Transit wrapping. Private files, stdin/TTY administration,
actual encryption, durable audit and multi-process invalidation remain pending.

Actual validation on 2026-12-12, all exit 0:

- `cargo test --locked -p fastgentic-provider-contracts --lib`: eight passed.
  Covers stale CAS, duplicate add, tombstone recreation, separate authorities,
  revocation, tenant/name denial, metadata rejection and every bound AAD field.
- `cargo clippy --locked -p fastgentic-provider-contracts --all-targets -- -D warnings`.
- Actual pinned nightly/SDK `wasm32-wasip3` config-provider rebuild.
- Explicit actual signed P3 worker/config provider plus real SQLite journal:
  one passed, 67.56 seconds. This preserves the read path, not an unimplemented
  value-secret backend.

The explicit guest inventory contains 116 current inputs, retaining all 110
original digests. All four model/configuration/secrets briefs remain open.
