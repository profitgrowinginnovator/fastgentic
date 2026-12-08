# ADR 0006 — Single-owner filesystem profile for the local execution store

Adopted for the qualified local PR-04 profile.

The bundled SQLite WASI VFS implements file sync but its lock and unlock methods return success without locking. Two simultaneous connections could corrupt a shared database. The infrastructure component opens one connection per bounded invocation and uses a rollback journal with synchronous FULL.

The host serializes calls to a route with a filesystem binding. Registration takes a shared OS lock on each ancestor and an exclusive OS lock on the canonical directory. Descriptors stay open for the registration lifetime. The guest receives a preopen only when its signed grant and invocation scope both allow it. Handlers with these exclusive resources cannot suspend on child dispatch. The host's dependency inventory contains no SQLite library.

This local profile assumes an operator-controlled directory tree on a filesystem with working directory locks. Every writer must participate. Independent native SQLite clients, shared network volumes, bind mounts exposing alternate paths and changes to the directory tree during registration require separate qualification. An OS process exit releases the ownership locks. The qualification covers macOS arm64.

Execution records pin an application digest and store a bounded byte checkpoint. Each step creates a fresh component instance. The deployment must retain the previously signed release for outstanding executions. The state provider uses one transaction for a revision change and its outbox event. A potentially interrupted external call enters reconciliation unless the provider has a durable receipt.

Rollback requires stopping all writers and preserving the state directory together with its journal and signed application versions. Earlier hosts cannot drive these execution records.

The provider build includes the WASI VFS from libsqlite3-sys 0.40.0 with a local correction in demoDelete. The upstream parent-directory search increments the index from the terminating NUL. The corrected loop walks towards the beginning of the path. Cargo links this source into the guest using the SDK's P3 C compiler. The native host still uses the reviewed dependency closure. When upgrading SQLite, compare the vendored source against the corresponding upstream file.
