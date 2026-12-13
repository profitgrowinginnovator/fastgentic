# Signed database-to-Rig integration

Addendum 5 remains open. This slice connects the existing signed infrastructure
to genuine Rig calls and adds a versioned bootstrap to the external native
adapter. It does not publish a new CLI version or qualify a live cloud service.

The optional `signed-database` SDK feature loads actual signed SQL and identity
providers through the unchanged kernel. The runtime principal has only the three
fixed read statements needed for configuration, secret versions and ciphertext.
Requests must match the installed scope, schema, authorized names and exact
metadata/envelope projections. Writes, migrations and arbitrary SQL are rejected.
Identity requests allow only the independently derived profile/secret-read
permissions. Infrastructure failures never select a local or inline fallback.

The actual fixture uses:

- A signed P3 worker, signed P3 model carrier and real SQLite effect journal.
- The actual signed PostgreSQL provider and a task-owned TLS PostgreSQL service.
- The existing signed OIDC provider and disposable TLS Vault introspection.
- Fresh signed workload JWTs, real Vault login and the signed envelope-key
  provider's independently scoped unwrap operation.
- Genuine Rig 0.44 conversion against a controlled local OpenAI-compatible HTTP
  service. That model service is a protocol fixture, not live inference.

The first complete library integration passed in 140.15 seconds. It observes a
profile change and credential rotation without restart, rejects driving a
completed execution with the existing `Conflict` contract, retrieves the retained
result without another inference, and denies revoked identity before SQL or
assertion delivery. An initial test registration used the wrong model contract;
the corrected test preserves `local.model@1` and changes no frozen component.

The expanded integration also starts the actual Cargo-built `rig-adapter`
process from a private schema-3 descriptor. It transfers directory ownership
after dropping the prior read kernel, refreshes protected issuer files, reads a
projected workload assertion, and calls the rotated profile through the same
signed worker. It then revokes identity and removes the projected assertion;
the process returns `denied`, not an inference or missing-file fallback. This
expanded run passed in 194.16 seconds. The final guarded run passed in 193.95
seconds ([transcript](signed-database-rig-final.log)).

Scans cover the actual PostgreSQL table/WAL segment, application journal and
bounded native process diagnostics. Model credentials, gateway tokens, Vault
root/session tokens and raw data keys are not application inputs or replies.
The test's privileged credentials provision disposable fixtures only.

Schema 3 requires signed infrastructure and refuses legacy credential files,
development secret stores and local profile fallback. Its declared executable
mode is currently chat only. Other recognized modes return typed unsupported/
denied replies before backend callbacks; they cannot become ordinary chat.
Malformed private configuration errors omit the rejected value. The daemon
bounds concurrency to 16 and cancels owned work on shutdown.

Native Clippy and all 18 default protocol/process tests pass. The SDK lock retains all
292 previous registry version/source/checksum tuples while adding the optional
kernel/bootstrap dependencies. No root lock, kernel, compiler, host, WIT or
original guest source changed. CI now runs SDK formatting, lint and protocol
tests independently on all six existing native runner targets. Those SDK checks
do not establish prepared website support or Windows private-file ACL support.

Remaining addendum-5 work includes the public CLI/package integration, advanced
signed model modes, protected continuations, approved durable tools, embeddings/
index compatibility and House Buying/Travel profile migration.
