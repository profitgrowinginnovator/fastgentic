# ADR 0021. Native installation and operations

Status: proposed for release qualification.

The published v0.1.0 CLI delegates operations to Python. An air-gapped deployment therefore needs a compatible interpreter even when the signed WASM, host, compiler and data are already present.

The candidate implements public operations in the Rust CLI. A signed native installer contains the CLI, the qualified host and compiler, WAC, wasm-tools, profiles and templates. The source installation manifest pins the corresponding native asset by size and digest. Offline operators can transfer the verified executable. The release builder checks the actual source crate inventory and the embedded binary payload. The checked-out maintenance workspace disables direct Cargo publication.

A single host implementation continues to execute the WASM. The deployment ingress and scheduled jobs use existing contracts. The native deploy command builds with Docker Buildx and uses Google Application Default Credentials and authenticated REST APIs. The SDK's Rust loopback server uses the signed application and a fresh session identity. Browser and mobile consumers continue using the packed npm artefacts.

The release gate inspects each image layer, tests operator workflows in a networkless scratch container under strace, and exercises signed public installers. The audit lists Python still used by source-checkout examples and tests. The public release retains its published prerequisites until the candidate passes the mandatory platform and deployment checks. [Audit](../native-operations.md) · [Evidence](../evidence/native-operations.md)

## Windows filesystem ownership

The Windows ARM64 job built and signed the travel application, then failed to run its acceptance tests. The kernel reported `exclusive resource unavailable`. The candidate preserves the previously qualified engine. A separate probe opens and locks the same path and ancestors, reporting the failing Win32 call and error number.

Both Windows architectures reproduced Win32 error 5 when opening a directory with the frozen primitive. Using directory handles still failed to lock a byte range. The owner authorized a Windows-specific implementation and qualification. [Windows diagnostics](../evidence/native-operations.md)

The Windows kernel resolves a grant to its physical local-volume path. It opens the real hierarchy from root to leaf and retains directory handles with traversal access and delete sharing disabled. Each handle yields a stable volume and 128-bit file ID. A machine-local named pipe per object arbitrates ownership. Ancestors admit multiple server instances. The leaf requires the first and only instance, including for a read-only preopen, matching the existing kernel. The pipe accepts no data and rejects remote clients. The handle and its ownership are released when the process exits. This avoids storing lock files in a read-only mount or a caller-selected temporary directory. UNC and other nonlocal volumes fail closed. Multi-machine stores need external ownership coordination. [Windows file identity](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_id_info) · [Named pipe access](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)

The narrow Win32 FFI uses SDK layouts and explicit handle ownership. It introduces no kernel dependency. The builder applies the two digest-pinned sources only to a Windows checkout of the frozen engine, with its original Cargo.lock. macOS and Linux use the previous build inputs. The publication gate requires cross-process tests, an actual P3 SQLite owner-kill regression, signed travel execution and an installed CLI service invocation. Successful build jobs record the native host and compiler hashes.

The CLI service and offline site each use a regular lock file, separate from kernel ownership of WASI filesystem grants. Open these files for reading and writing without truncation before taking the nonblocking exclusive lock. Windows rejected the former append-only handle even in a newly created project. Only contention maps to the busy message. Other filesystem errors propagate to the caller.

## Consolidated PR-20 release

The release combines the native-operations and conveyancing PR histories. The source example guest tree now has an explicit path/digest inventory (`scripts/binstall/guest-source.json`), replacing a comparison against the pre-conveyancing source commit. Inventory additions, removals and byte changes fail closed. This source inventory does not assert that the stock release guest bytes were rebuilt: the stock registry/infrastructure and native engines retain their independently verified historical seed/digest checks. The full showcase builds its optional P3 components from the current pinned source with the documented source bootstrap. Source-example and stock CLI qualifications remain distinct. The source lock retains the PR-20 serde_json and jsonschema security/compatibility fixes.

The owner authorised a GitHub native preview while the qualified self-hosted release runner is unavailable. The preview waits for all six hosted native builds and Windows ownership checks, uses the existing release signing identity, verifies public asset bytes/signatures, and marks the GitHub release as prerelease without changing the latest stable release or publishing a Cargo package. Stable publication retains its original PostgreSQL/image and production-packaging dependencies. It can promote those exact verified preview bytes only after those gates pass.
