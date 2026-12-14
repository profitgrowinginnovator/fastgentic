# Native development configuration

The Rust CLI provides config add/update/remove/get/list, with explicit project,
environment, application and tenant selection. The layer option selects the
administrative layer; get resolves all four layers and returns source/version.
Non-secret JSON values live in private managed config.env files under a separate
configuration namespace. Secret files remain separate and are never mounted into
the signed config provider. Values are data, never shell input.

Platform, environment and application defaults are shared at their actual scopes.
Tenant overrides, null, absence and removal are distinct. Removal blocks fallback;
update against the tombstone version restores a value. Mutations require exact
CAS revisions and preserve other keys. Credential-shaped object fields are
rejected. Runtime grants remain separate from operator selections.

Native reads lock the four layers in a consistent order. Signed P3 reads require
an additional explicit read-only fs:config-values grant, validate every record,
and require two identical bounded snapshots before resolution. Invalid or
unstable input fails closed. Existing static-record bindings remain supported.
The backend is explicitly Unix local development; Windows ACLs, production
storage, distributed invalidation and cloud secrets remain open acceptance work.

Actual validation on 2026-12-12:

- Both real signed P3 worker/provider/SQLite tests passed in 71.46 seconds,
  including live Rust CLI mutations, tombstones without fallback, actor/key
  denial and cross-tenant denial. No secrets mount was granted.
- Four real private-file tests and eight contract tests passed. Two config CLI
  tests passed in 3.19 seconds; concurrent secret CLI and actual hidden/cancelled
  TTY tests passed in 0.29 seconds with OS PTY access.
- Existing signed model/local-secret/HTTP/SQLite integration passed in 70.41
  seconds after the shared codec change, including live removal/restoration and
  durable unknown-effect/no-retry behaviour.
- Public CLI and contract/local-backend Clippy with all targets and warnings denied passed.
- Real Rig HTTP protocol regression passed in 0.59 seconds after permitting its
  loopback test listener; the sandboxed attempt failed with PermissionDenied.
- Actual P3 provider compilation passed with the isolated pinned nightly/WASI SDK.

Reproduce signed integration with FASTGENTIC_CONFIG_GUESTS pointing at freshly
built wasm32-wasip3 guests, FASTGENTIC_TEST_CLI at the actual Rust executable and
FASTGENTIC_CONFIG_STORE_WASM at the qualified SQLite infrastructure, then run:

```sh
cargo test --locked --offline -p fastgentic-provider-contracts \
  --test signed_config -- --ignored --nocapture
```
