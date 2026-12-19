# ADR 0036 — Bound signed definition export independently of invocation

Status: proposed for review with PR #74. The owner approved preparing the
2 MiB export ceiling for the draft on 15 December 2026.

## Decision

Use one 2 MiB limit for the compiler's resolved definition and the kernel's
signed definition export. The existing WASI P3 WIT function
`export-definition() -> list<u8>` and its version stay the same. Individual
authored modules and runtime invocation input, step output, and checkpoints
retain their 64 KiB limits.

The kernel checks the returned list length during canonical ABI lifting.
Wasmtime validates its guest memory range. Over-limit lists produce the existing
`InvalidInput` result without allocating or copying the list into host memory.
Within the limit, Wasmtime copies the bytes before running the guest's
canonical post-return, when guest cleanup can modify or free the memory. Using a
borrowed list after the call completes would risk returning modified bytes.

The host-side lift uses the pinned Wasmtime type's `list<u8>` layout and delegates
range checking and copying to Wasmtime. Both operations run during the same
lift and in the same store. This adapter depends on Wasmtime's internal lift
interface. Wasmtime upgrades must revalidate it with the signed export tests.

## Compatibility and validation

Signature verification, tenant and invoke-scope checks, store admission, memory
limits, fuel and timeouts still apply. Each successful export can allocate at
most 2 MiB of host output under the existing export admission. Existing signed
components use the same calling convention. Containers and executables with
the old kernel still reject exports above 64 KiB. Standard execution payloads and
durable checkpoints remain compatible.

Qualify a signed modular round trip above 64 KiB, the exact 2 MiB boundary,
over-limit rejection, and denial for a caller without the invoke scope. Keep
the signed runtime, compiler, and architecture checks as release evidence.
Rollback reverts the compiler and export ceiling together. Signed bytes and
old artifacts need no migration. Artifacts over the prior export ceiling
still require a kernel that supports their definition size for live export.
