# RD-3 compiler qualification

## Candidate and scope

[RD-3 brief](../../prs/PR-RD-3.md) SHA-256 `c5642ff0dbbfaeab74c4badb32cde3f77c19a72d6d160b3af1afdc64e846601a`. Protected base `1604332bd96e0e7620a77d13e8e34981cd6c35ac9e412d7df7c73450c66e11d5`. The six Symphony files were recovered verbatim at `33943439dff3f5ea1b1bf449883bcebe31c339c5478f1b5adc9ece69ea9b7b13`. The tested compiler and authoring changes are at `497e21325a159f3f58daf268b93745e8987caeadbf23d312e43ec8cb7ad995f8` in the isolated checkout.

The compiler validates the versioned JSON envelope and composes installed capability extensions. It resolves identical includes once, pins each source digest and rejects conflicting values, a cycle or a path outside the source root. The existing 64 KiB application payload and WASI P3 ABI still apply. The [authoring guide](../application-authoring.md) records the limit and how to split reusable source modules.

The signed UI resource supports a bounded subset of the actual JSON-render 0.23.2 spec. The compiler accepts the reviewed `Answer` and `RecordDetail` element forms, checks `on` event references, and rejects an invalid tree, undeclared action, unsupported component, or executable resource keys. The SDK's `RecordDetail@1` descriptor and both existing signed legacy shapes remain compatible. The runtime owns authorization. The existing React SDK has no generic path that discovers and renders an arbitrary newly exported tree. Shared browser discovery, richer catalogue composition and visual qualification belong to RD-8.

## Local checks

- Apple Silicon macOS. Rust/Cargo 1.97.0, `wac-cli 0.12.0`, `wasm-tools 1.264.0`. The controller selected the retained dependency libraries using their recorded Cargo fingerprints and rebuilt the exact candidate compiler and test executable with Rust 1.97.0 and warnings denied. Existing Wasmtime and native dependencies were retained. Builds and tests ran with one build job and one test thread.
- Compiler integration suite against staged WASI P3 registry fixtures with `P3_DEV_ROOT=/private/tmp/fastgentic-p3-qualification`. **12 passed in 82.26 seconds.** This exercised real WAC composition, byte-identical builds, signed invocation and canonical export, registry extension without host/compiler rebuild, pinned dependency tampering, unsupported schema, unsafe paths, grant ceilings and bounded presentation validation. Both existing presentation descriptors composed unchanged.
- Kernel signed runtime suite rebuilt from the unchanged native kernel test source against its retained libraries and local `wasm32-wasip3` fixture. **4 passed in 27.19 seconds.** This exercised signature, digest, identity, resource and cancellation boundaries. Kernel fixture SHA-256 `81420562048259052a35b93323dc09f1b7191d33541f4fe6718ab36a877161ef`.
- The installed `@json-render/core` 0.23.2 `validateSpec` API accepted the exported composition with `valid: true` and no issues. Schema JSON parsing, compiler library Clippy with warnings denied, `cargo fmt --all -- --check` and diff whitespace checks passed.
- Cached Cargo Audit against advisory database commit `9af89d8dc6de67777f9d58b78106c8add835ea2b` found zero vulnerabilities and the existing `chrono 0.4.45` unmaintained warning `RUSTSEC-2026-0543`. Cargo manifests and the dependency lockfile are unchanged. Hosted security checks still apply.

The signed compiler round-trip produced a 1,078-byte canonical definition with SHA-256 `04bb1f834bacd56b2be32c355f7a05c1292fcd58b1fec3cb15bbedabc0f6a1a7` and a 3,812,821-byte portable component with SHA-256 `c181bde35f395bf525a5ea12c7a849d0857d00c3dc159c7e99ae5567cda95559`. The extension regression recorded identical host SHA-256 `da6d045764beefe6ce1c15a617832376e1dc2e47c0d6ff44c1e95da94727b1f4` and compiler SHA-256 `409c5c09efb2da09772226f9ec60e26c48733b67c69975cf00d6bd58f1c46602` before and after replacing the registered extension.

The compiler and kernel tests used real compiled WASI P3 components and synthetic signing roots. No SDK, browser application, host, WIT, runtime configuration, or release workflow was changed. Guest lint, a clean Cargo rebuild and hosted gates still require their own results. No merge, publication or deployment was performed.

## Signed flow, record and presentation

In a fresh synthetic Travel project from installed Fastgentic 0.3.0, the
candidate compiler built a `case_summary` flow that calls the existing
`travel.case_status@1` record capability and maps its persisted status to
the flow output. The source added a declared lookup action and a
`RecordDetail@1` view with `case_id` and `status` fields. The disposable
extension registry granted the flow the existing local call and record
permissions under its normal registered ceiling. The flow, record runtime,
SQLite infrastructure and SDK were existing components.

```sh
P3_DEV_ROOT=/private/tmp/fastgentic-p3-qualification \
  target/debug/fastgentic-compiler build \
  "$project/source/application.json" "$project/.fastgentic/registry" "$project/compiled"
```

The installed CLI signed the new component using `package-profile` and the
disposable project's development key. `fastgentic inspect application.wasm`
reported `verified: true` and ABI `fastgentic:runtime/application@0.1.0`.
`fastgentic export application.wasm -o signed-export.json` matched the compiler's
`definition.json` byte for byte. Pinned `wasm-tools component wit` showed WASI
0.3 imports.

The local CLI executed the signed application over its Unix socket. A first
invocation of `travel.open_case --input case.json` committed `TRIP1` through
the signed SQLite provider. `travel.case_summary --input lookup.json` invoked
the record capability from inside the flow and completed with
`{"case_id":"TRIP1","status":"awaiting_choice"}`. The installed shared SDK's
`FastgenticRecordDetail` rendered the signed exported descriptor with that
actual output in a server-rendered probe. The resulting HTML contained the
case and status. This exercise explicitly passed the signed descriptor to
the SDK component. Automatic discovery and browser interaction remain RD-8
work. The local service stopped after the test.

| Artifact | SHA-256 |
| --- | --- |
| Portable Travel component | `9babc7e54f2b3df8ac2b057da74b31c6505402fcef1430021624248cb10665da` |
| Compiler definition and signed export | `29e09102c934e3b9c0e89675a4c8a7519539e758db3633947127de1b276a593e` |
| Resolved application lock | `31b9eaf6791c70d3dd465a1ed01a28d2388d7792246845f2a0781cf13ac73a1a` |
| Flow receipt | `ae50a8f6c9fff3bf1956e08f7cc7ca7019ac5e05bae98533d9bf0a2a8cabc2a7` |
| Rendered record HTML | `14648fb820fe3792b26bf0d7f07fad0330b8e4aeb7c4ff71a8af03ec128a59ed` |
| Installed SDK record renderer | `a13ab2e75251fa5a2ea6472a2485435df1ca3cb6265936f62eb72d5267205af1` |

## Crash recovery and rebuilt guests

Recovery commit `95401897b1d765443bcc63769a3eaacb2e6e7df1ac83a67ea632b8f3e710508e`
restores bounded composition for definitions up to 2 MiB and preserves existing
legacy action descriptors. The signing follow-up uses the same definition
budget when reading canonical capability grants. The runtime export and
invocation contracts still retain their 64 KiB limits.

On Apple Silicon macOS 26.1, the clean native compiler and kernel test build
used Rust/Cargo 1.97.0. Rebuilding the guest fixtures used the pinned
2026-12-05 WASI P3 nightly, verified WASI SDK 34, WAC 0.12.0 and wasm-tools
1.264.0. With the newly built fixtures, all 13 compiler integration tests
passed in 71.03s and all four signed kernel tests in 19.70s. The compiler
unit and resource-policy tests also passed. Compiler and guest Clippy,
formatting, the native architecture check and all 47 SDK tests passed.

The signing follow-up adds signature verification to the existing large
definition regression. That regression passed in 4.98s. The compiler CLI
signed an 80,730-byte canonical definition using a disposable test key. The
published Fastgentic 0.1.0 CLI exported the small signed fixture byte for byte
and returned `InvalidInput` for the large signed artifact, without creating an
output file. This isolates the remaining export gate to the existing kernel
limit after signing succeeds.

| Large signed fixture artifact | SHA-256 |
| --- | --- |
| Composed WASM | `4daab2b9dd1cbedd3dd45c2a0f7669971a14fa3f6d456e0a7719a8e3e197d124` |
| Detached signed release | `7d65b3a1bf5798d4df0f34dd6a9d0937aa79d390f35e29848a9ae782a167e98c` |
| Canonical JSON | `9961c98e171b59f3bf211270253ef1f75c80d080931e682f8c254913af798e7c` |

## Bounded signed export follow-up

The draft kernel now checks the same 2 MiB limit as the compiler while lifting
the canonical definition. It copies accepted bytes before the guest's
post-return cleanup. The WIT version and the 64 KiB execution payload limits
stay in place. [ADR 0036](../adr/0036-bounded-signed-definition-export.md)
records the resource boundary and Wasmtime upgrade check.

With the rebuilt WASI P3 fixtures, the signed 80,730-byte application exported
its canonical definition byte for byte and invoked its signed capability under
default kernel limits. The focused round-trip test took 9.85s. The separate
signed boundary test accepted exactly 2 MiB, rejected one byte more, and denied
a principal missing the invoke scope. It took 17.77s. This fixture uses a 40
million fuel budget to account for the toy guest copying the entire list from
another component. At the default fuel budget that fixture traps in the guest
before reaching the host length check. The production fuel policy stays in
place, so successful export also depends on a component fitting its guest
resource budget.

Compiler and kernel Clippy, formatting, the native dependency allowlists, and
the vendored WIT and constitution checks passed locally.
