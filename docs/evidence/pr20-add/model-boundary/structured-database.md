# Signed database structured model qualification

Executed from the owning feature checkout on Apple Silicon macOS, 2026-12-13,
with native Rust 1.97.0, two build jobs, incremental compilation disabled and
native dev/test debug information disabled. Existing pinned P3 artifacts are
required; native callbacks do not replace the SQL, identity or key providers.

The schema-3 process and SDK backend now dispatch chat and structured operations
through explicit neutral variants. The trusted schema registry is compiled at
startup; an uninstalled schema is rejected before invoking the database backend.
The deployment permits only implemented capabilities and requires installed
schemas for structured authority. Structured-only grants do not acquire chat.
Each operation refreshes its profile through signed SQL/OIDC, obtains fresh JWT
workload authority and resolves the encrypted selected credential through the
signed Vault key provider under the same absolute deadline. Startup profile data
remains a ceiling, never an outage fallback. Provider text is locally validated;
invalid text is withheld and usage retained, without another inference attempt.

Actual qualification:

- Full structured-only workflow: 1 passed, 199.09s, exit 0.
- Final shared chat and structured real-service regression: **2 passed,
  393.56s**, exit 0. Both library/carrier and actual standalone schema-3 process
  use the real signed PostgreSQL/OIDC/key routes, signed worker/carrier and
  SQLite execution journal. Profiles and encrypted model credentials rotate
  without restart; completed execution replay does not infer again. Revocation
  denies before SQL or workload assertion access. Actual table, WAL, journal and
  process diagnostics are scanned for the credential canaries.
- SDK default regression: 19 passed, 0 failed. The old chat-only backend wrapper
  also rejects structured requests explicitly before its callback, and preserves
  existing unsupported-stream/discovery behavior.
- SDK all-target Clippy with `-D warnings`, both relevant format checks and
  changed-source Gitleaks: exit 0. Dependency locks and P3 artifact/source pins
  are unchanged from the preceding structured slice.

Raw results: `structured-database-workflow.log`,
`structured-database-regressions.log`, `structured-database-sdk-tests.log` and
`structured-database-clippy.log` in this directory. Only the external model HTTP
protocol is controlled. No live cloud, paid model, Windows private-file ACL or
prepared website migration is established by these fixtures. Streaming, tools,
continuations, embeddings and public package/demo integration remain open;
addendum 5 stays in `prs/`.
