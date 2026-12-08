# ADR 0020. Native installation and operations

Status: proposed for release qualification.

The published v0.1.0 CLI delegates operations to Python. An air-gapped deployment therefore needs a compatible interpreter even when the signed WASM, host, compiler and data are already present.

The candidate implements public operations in the Rust CLI. A signed native installer contains the CLI, the qualified host and compiler, WAC, wasm-tools, profiles and templates. The source installation manifest pins the corresponding native asset by size and digest. Offline operators can transfer the verified executable. The release builder checks the actual source crate inventory and the embedded binary payload. The checked-out maintenance workspace disables direct Cargo publication.

A single host implementation continues to execute the WASM. The deployment ingress and scheduled jobs use existing contracts. The native deploy command builds with Docker Buildx and uses Google Application Default Credentials and authenticated REST APIs. The SDK's Rust loopback server uses the signed application and a fresh session identity. Browser and mobile consumers continue using the packed npm artefacts.

The release gate inspects each image layer, tests operator workflows in a networkless scratch container under strace, and exercises signed public installers. The audit lists Python still used by source-checkout examples and tests. The public release retains its published prerequisites until the candidate passes the mandatory platform and deployment checks. [Audit](../native-operations.md) · [Evidence](../evidence/native-operations.md)

## Windows filesystem ownership

The Windows ARM64 job built and signed the travel application, then failed to run its acceptance tests. The kernel reported `exclusive resource unavailable`. The candidate preserves the previously qualified engine. A separate probe opens and locks the same path and ancestors, reporting the failing Win32 call and error number.

If the directory primitive is confirmed as the failure, qualify a Windows-specific implementation of the existing filesystem grant contract. It must deny concurrent writable grants to the same directory or overlapping ancestors across processes, allow compatible readers, work on read-only mounts, preserve alias handling, and release ownership after process exit. Use the retained scoped-filesystem suite plus cross-process tests on both Windows architectures before pinning a Windows host. Windows directory handles require specific open flags, and Win32 file locking operates on byte ranges. Simply skipping an unsuccessful directory lock would violate the contract. [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew) · [LockFileEx](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-lockfileex)
