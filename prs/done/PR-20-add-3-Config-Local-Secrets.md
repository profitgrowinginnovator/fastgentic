# PR-20-add-3 — Scoped configuration and local secret administration

## Objective

Implement one consistent configuration and value-secret API, local development backend, native CLI and authorization-aware runtime resolution. Preserve the prior signing-key provider and its contracts.

## Implementation

- Use PR-20-add-2 contract and the actual existing environment/project configuration path. Support documented environment, application and, where authenticated identity exists, tenant scopes. Explicit precedence and source reporting must match the rest of Fastgentic; absence never implicitly crosses tenant boundaries. An operator CLI flag must not expand a worker's signed permissions. Use versioned metadata and compare-and-swap for concurrent writes.
- Provide `fastgentic config add|update|remove|get|list` and `fastgentic secret add|update|remove|list`; use unambiguous scope selection, clear errors for duplicate add/missing update and explicit upsert where implemented. Machine-readable output and non-interactive automation must not expose secrets. Secret input through hidden TTY or stdin, not process arguments or shell history. `secret list` shows only authorized names and metadata. If `config get` can print values, forbid storing secret-designated fields as ordinary config and document that config is non-secret.
- Implement local `.env`-based configuration and secret files under private, selected project/environment scope with restrictive permissions; use robust escaping/parsing or an existing library, not shell execution. Use `.gitignore` for generated files and warn when existing repository rules cannot protect them. Describe that local `.env` secret values are plaintext; block this backend as a production default. Consider cross-platform limitations; do not silently fall back to world-readable files.
- Make updates atomic and safe against concurrent read-modify-write, symlinks and interrupted writes; define how multiple processes observe changes. Separate protected local files by scope and separate config from secrets. Do not overwrite unrelated keys or drop existing configuration. Avoid storing values in SQLite/logs/checkpoints by accident.
- Provide runtime cache with bounded capacity and TTL, clear per-scope invalidation after local change/removal, version checking and explicit outage policy. Authorization must be checked independently on every access, even when a value is cached. Do not serve stale secrets to a revoked identity. State that plaintext memory protection/zeroization is best effort.
- Integrate named model profiles with references only, and demonstrate a real signed worker routed through a provider that resolves an authorized credential without returning it to the worker. Use deterministic test model/provider fixture. Include documentation, migration from existing file bindings where supported, and clear status for cloud backends.

## Acceptance

Real CLI workflows for add/update/get/list/remove, TTY/stdin and scope resolution are documented and tested. Tests cover add-vs-update semantics, override precedence, unauthorized user/tenant, process-visible invalidation, concurrent edits, symlinks, private file modes, secret leakage, existing signing regression and durable worker behaviour. An offline demo works with no cloud or paid provider. Actual cloud storage and multi-instance consistency are not claimed in this PR unless implemented and tested.
