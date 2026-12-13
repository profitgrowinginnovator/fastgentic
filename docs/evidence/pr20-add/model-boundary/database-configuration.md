# Non-secret configuration through signed SQL

The native configuration binding uses the existing versioned configuration/admin
contracts and the actual signed SQLite or PostgreSQL provider. It introduces no
kernel/compiler branch or guest-source modification. Configuration has a separate
table and metadata-only audit, distinct from encrypted value-secret envelopes.

Trusted installation supplies fixed statements for the exact project, environment,
application and tenant's authorized layers. A primary read atomically selects the
most specific existing layer; an explicit tombstone stops fallback. Decoding checks
scope, key, version, state, row shape and the non-secret field rules again. Encoded
records are bounded to 8 KiB and reads return at most one record, respecting both
frozen SQL providers' 8 KiB cell/24 KiB response budgets. Endpoint/identity policy
and runtime grants remain independently controlled by the service, not request JSON.

Administration validates actor, key, scope and operation before SQL. Add uses atomic
absence checking; update/remove use transactional revision CAS. Metadata audit is
written by the same database transaction. Enumeration returns only authorized key,
scope, state and version. Credential-designated fields are rejected before writes.

The additive table migration explicitly requests schema 1 to 2. Nothing migrates
user or production data automatically. Existing encrypted records keep their value
versions and audit history; a trusted native value-store binding explicitly selects
schema 2 after migration. Default existing bindings continue to request schema 1;
unknown versions are rejected and a mismatched database version fails closed.

Actual local validation on Apple Silicon macOS 26.1, Rust/Cargo 1.97.0, exit 0:

- Eleven isolated tests passed, including actual SQLite precedence/CAS/tombstones,
  metadata-only audit, malformed/foreign/inconsistent replies, prohibited credential
  fields and explicit value-store schema selection. These isolated SQL tests do not
  impersonate the signed component or execution engine.
- Both actual signed P3/SQLite and P3/TLS PostgreSQL integrations passed in 221.48s
  ([output](database-configuration.log)). The original encrypted-secret/Vault suite
  stayed enabled, including two actual runtime processes, rotation/rewrap/removal,
  dropped/reordered invalidations, injected SQL outage, retained keys and revocation.
- The real configuration path migrated to schema 2, exercised all four precedence
  layers, duplicate add and two genuinely concurrent update requests with exactly
  one winner, then removed the tenant override without falling back. Metadata
  enumeration exposed no values. Both databases retained six configuration audit
  events and the four original secret events. Schema-2 secret reads retained the
  original tombstone and history without resetting any records.
- Native formatting and all-target Clippy with warnings denied passed. No dependency
  version changed. The integration command uses the existing SQLite/PostgreSQL/Vault
  fixture variables and `cargo test --locked --offline -p fastgentic-value-secrets
  --test vault vault_envelopes_ -- --ignored --nocapture --test-threads=1`.

Two earlier integration attempts failed and were not counted as passes: a generated
request used `params` instead of the existing provider's `parameters` field
(204.91s), then the test attempted removal using its pre-update record (251.36s).
The request was corrected and the stale record was rejected as designed. The
corrected configuration/CAS suite passed in 249.71s; the final 221.48s run additionally
verified post-migration secret compatibility and audit retention. No resource limit
was raised, uncertainty retried, result suppressed or production data migrated.

This is a qualified native service/database slice. Public CLI production backend
selection, automatic workload renewal and use of this database by the running Rig
binary remain separate integration work. The four addenda remain open; no cloud or
completed release is claimed. Current CLI-managed Rig profiles still use the
separately qualified private local-development configuration backend.
