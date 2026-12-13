# PR-20-add-3 completion

Completed implementation and local-development acceptance on 2026-12-13 in the
unified configuration/secrets feature bundle. This is not a claim that the bundle
has merged or that its commands are included in published Fastgentic 0.3.0.
The [user guide](../../configuration-and-secrets.md) contains runnable commands,
precedence, migration/rollback and explicit platform/production boundaries.

## Acceptance mapping

| Requirement | Delivered behavior and actual check |
| --- | --- |
| Scoped configuration and precedence | Explicit project/environment/application/tenant; operator flag > process environment > project > local; four authorized layers with source/version and tombstones. Real CLI, file-store and signed P3 tests. No worker grant expansion. |
| Native administration | Rust config add/update/remove/get/list and secret add/update/remove/list; missing update does not upsert, duplicate add fails, exact-version concurrent CAS. Five actual CLI tests include input secrecy, hidden terminal/cancellation and import of a retained legacy token file. |
| Private development files | Separate managed config.env/secrets.env, robust encoded/JSON escaping, owner-only directories/files, no symlink/hard-link following, preservation of unrelated keys and ignore-rule warnings. Plaintext backend is explicit and production-default use is refused. |
| Atomic and interrupted writes | Owner-only bounded lock; file sync, atomic rename and directory sync; uncertain post-rename sync is typed. Real child processes are killed after temporary-file sync and after rename. Old/new complete versions, unrelated values, private modes, lock release and versioned recovery are verified. Fault barriers exist only in the unit-test binary. |
| Cache and authorization | Capacity 32 and TTL one second; scope/actor/handle checks before cache use; checked file identity and modes on every access; live changes/removal and unreadable/locked files fail closed. No cached authority/stale-on-outage fallback. Zeroization is documented as best effort. |
| Signed model/profile integration | Actual signed P3 worker/carrier, genuine Rig HTTP and SQLite journal; CLI-managed profiles and separately authorized secret references; live update/removal/restoration without credential disclosure or automatic uncertain-effect retry. Both integrations pass. |
| Signing compatibility | Actual unchanged signed P3 Ed25519 Vault provider passes its regression alongside real envelope tests. Prior signing files/contracts are preserved. |
| Offline and migration | Deterministic loopback provider needs no paid service or production credential. Native private-file import preserves the original token; old descriptor/file selection remains supported. The guide provides explicit migration/rollback without automatic deletion. |

## Qualified scope

The brief explicitly requires considering platform limitations and forbids
insecure fallback. Unix private-file storage is implemented; non-Unix returns
`UnsupportedPlatform` before creating a store. Windows ACL/TTY implementation
is not claimed. Completing the six-platform prepared website goal remains
separate work; this milestone does not waive it.

This is a local plaintext development backend. Production CLI/adapter loading,
issuer delivery, signed key-provider routing and full restore remain open in
addendum 4. Advanced model modes and prepared-demo migration remain open in
addendum 5. The wider architecture addendum 2 also remains open. No cloud or
distributed-local-filesystem consistency claim is made.

## Actual checks

Apple Silicon macOS; Rust 1.97.0 (`2d8144b78`), Cargo 1.97.0 (`c980f4866`). All
commands below exited 0. Development builds used `CARGO_INCREMENTAL=0`,
`CARGO_BUILD_JOBS=2`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`:

```sh
cargo test --locked --offline -p fastgentic-local-values
cargo test --locked --offline -p fastgentic --test local_values_cli --test local_configuration_cli
cargo clippy --locked --offline -p fastgentic -p fastgentic-local-values -p fastgentic-provider-contracts --all-targets -- -D warnings
cargo test --locked --offline -p fastgentic-provider-contracts --test signed_config -- --ignored --nocapture --test-threads=1
cargo test --locked --offline -p fastgentic-provider-contracts --test signed_model -- --ignored --nocapture --test-threads=1
cargo test --locked --offline -p fastgentic-value-secrets --test vault envelope_operations_preserve_existing_signed_ed25519_provider -- --ignored --nocapture
cargo fmt --all -- --check
target/debug/fastgentic-distribution check-sources
```

The signed commands selected the actual owning-checkout CLI/adapter, preserved
P3 config/model/worker guests, qualified SQLite infrastructure and disposable TLS
Vault/unchanged optimized signing component. No mock WASM or P1/P2 substitution.

- Local files/cache: 8 passed; the one default-ignored private child entrypoint
  is invoked and killed twice by the passing parent crash test (4.18s).
- CLI: 2 configuration + 3 secret tests passed; the latter include real OS PTY.
- Signed configuration: 2 passed in 124.00s.
- Signed model/profile/secret: 2 passed in 126.65s.
- Unchanged signed Ed25519/Vault: 1 passed in 18.75s; 10 unrelated Vault fixture
  entrypoints filtered out, not reported as passes.
- Formatting, all-target Clippy and original source/digest checks passed.

Process termination is tested; hardware power loss, secure disk erasure,
Windows ACLs and complete production backup/restore are not inferred from it.
Private orphan temporary files can remain after a kill and are ignored by normal
resolution. Existing audit policy and dependency pins are unchanged.

Logs: [local](addendum-3-local.log), [CLI](addendum-3-cli.log),
[Clippy](addendum-3-clippy.log), [signed config](addendum-3-signed-config.log),
[signed model](addendum-3-signed-model.log), [signing](addendum-3-signing.log),
[source pins](addendum-3-source-pins.log).
