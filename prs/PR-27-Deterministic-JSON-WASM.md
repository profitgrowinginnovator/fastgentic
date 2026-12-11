# PR-27 — Reproducible JSON to WASM and round-trip export

## Goal

Make creation of portable WASM from Fastgentic JSON a reliable, reproducible platform capability usable by the CLI and authoring worker. The same canonical inputs, dependency bytes, compiler/toolchain, configuration and declared target must produce byte-identical WASM across independent builds under the supported reproducibility contract.

## Instructions

- Inspect existing compiler, canonicalization, dependency resolution, export, component signing, composition and tests. Preserve the single application WASM model and separate infrastructure artifact where applicable. Define exactly which source documents produce each WASM and which are non-compilable references or operator configuration.
- Implement or complete a shared Rust build API and CLI path: canonicalize validated JSON; resolve immutable, content-verified dependencies with a lock/manifest; validate semantics and permissions; compose WASM using the actual toolchain; verify the resulting artifact; return the portable WASM, canonical JSON, dependency manifest, digest and compiler/toolchain fingerprint. The platform must not execute the generated worker as a side effect of compiling.
- Control nondeterminism: canonical ordering/encoding, stable IDs, metadata and archive ordering, fixed tool versions, pinned component bytes, environment inputs and paths. Identify and remove or deterministically derive nonces, timestamps and random identifiers affecting the portable output. If an optional signing envelope contains expiration or a timestamp, define it separately from the reproducible unsigned artifact, or fix signing inputs explicitly; prove reproducibility for the declared signed case if claimed. Do not weaken security or expose signing keys. Native AOT cache output is distinct and not a cross-platform portable WASM.
- Test two independent clean builds on the same supported environment in different directories, including repeated process/build executions; compare raw bytes and SHA-256 and explain tooling versions. Where reproducibility across OS or architectures is claimed, run those separate real environments. If a tool cannot produce byte-identical output, fix the pipeline where possible; otherwise leave acceptance unmet and document root cause and actionable follow-up, not semantic equivalence disguised as byte equality.
- Export a canonical JSON definition from WASM without needing the original source tree. Define and test round-trip semantics: JSON → WASM → JSON → WASM produces the same canonical definition and bytes when the complete lock, config and toolchain are preserved. Ensure multiple related files are represented correctly and no credentials are embedded. Report useful structured failure when a required original dependency or fingerprint cannot be recovered.
- Include validation against changed dependency bytes, mismatched pins, changed config, invalid signatures, unknown fields and missing dependency. Show genuinely different inputs can produce a different output, and do not confuse reproducible compilation with deterministic agent responses or external-service outcomes.

## Acceptance

- A documented public library and CLI path produces canonical JSON, portable WASM, manifest and digest, and exports JSON from WASM. Tests prove exact bytes across two independent clean builds with explicit toolchain and dependency pins, plus round-trip reproduction.
- The compilation path requires no LLM, real cloud or deployment. Signing/publishing/execution remain explicit. Security, versioning and existing signed-WASM checks continue to pass.
