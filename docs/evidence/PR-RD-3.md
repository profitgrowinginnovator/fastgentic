# RD-3 compiler qualification

## Candidate and scope

[RD-3 brief](../../prs/done/PR-RD-3.md) SHA-256 `c5642ff0dbbfaeab74c4badb32cde3f77c19a72d6d160b3af1afdc64e846601a`. Protected base `1604332bd96e0e7620a77d13e8e34981cd6c35ac9e412d7df7c73450c66e11d5`. The six Symphony files were recovered verbatim at `33943439dff3f5ea1b1bf449883bcebe31c339c5478f1b5adc9ece69ea9b7b13`. The tested compiler and authoring changes are at `497e21325a159f3f58daf268b93745e8987caeadbf23d312e43ec8cb7ad995f8` in the isolated checkout.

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

## Local acceptance candidate

Independent local code review approved source and test head
`9e867e8cfb6da31f32bd49755a0b2bd4bbf94a6947f84db20fc1811da40c4d5d`.
The first review identified two defects. A recursive UI walk interpreted
literal action parameters and element identifiers as action references.
The compiler now checks the defined JSON-render handler positions and the
round-trip regression includes literal parameters named `action` and
`actions`. A failed read also left the previous result visible beside the
error. The SDK now suppresses the stale result; the browser regression
tests a real HTTP 401 while the same workspace remains mounted.

The compiler treats capability permissions as a bounded set. Input order
no longer changes canonical definition or WASM bytes. Duplicate grants and
grants above the registered ceiling fail. Native compilation of a lowerer
is reused for its two deterministic passes. Each pass instantiates a fresh
isolated store and retains the same fuel, authority and timeout policy.

On Rust 1.97.0 with the rebuilt WASI P3 guests, all 15 compiler integration
tests, the compiler unit and resource-policy tests, and four signed runtime
tests passed locally. A targeted signed compiler rerun passed the additional
oversized source-module rejection and the review's literal-parameter case.
All 47 SDK tests passed using Node 24.18.0 and npm 12.0.2. Formatting,
compiler/kernel Clippy, vendored WIT, dependency allowlists, constitution and
the redacted secret scan passed. The current local acceptance commits were
not pushed individually.

The Travel proof composes the existing flow and record runtimes and reads
the synthetic case from the signed SQLite provider. One JSON-only iteration
adds a human-readable status field to the same signed application. Portable
WASM changed from `ceb5d8d68d6976e7582fd240fabe40dc0303d71d5b895b8ffa24c447f27ddeaa`
to `07942d8187307d5302c15f681c220bf42e62095ee341f6286a999f32c49fe420`.
The new verified canonical export SHA-256 is
`a52d8f490c74176544e849b5cae6cc63ccf9f780d37d6316cb6fe130e91703d5`.
The native host SHA-256 stayed
`20bfd87b1fc015c9850e3e8e40f5b78587aff369c0e0e61994666ca20f940dbe`.

The browser harness is test-only. The browser uses the existing React SDK
and live authenticated gateway with no intercepted responses. It receives
the verified signed SDK record descriptor as fixture data and uses the
shared JSON-render registry. Authenticated capability discovery advertises
the alias; unauthorized discovery is denied. Automatic signed view
discovery and the full product catalogue and shared shell remain RD-8
acceptance items under DESIGN.md. The compiler contract does not claim
an unchanged gateway already discovers render trees.

No production path was retired. The obsolete schema-ambiguous UI walk
was removed from the typed UI path, and the duplicate native lowerer
compilation was removed from each paired deterministic check. Cross-release
activation and durable execution pinning remain within their respective
runtime and registry milestones.

### Live browser result

The final single-step Travel flow reads the persisted case and maps the
returned status to a user-facing label inside the signed definition.
The canonical definition for this last JSON-only iteration is
`ae3438559ddf31e09fec774634a816afa87225eb6d05b6569fc1654693fadc52`
and its portable WASM is
`3ce9bf6fbfae3600da19ecca9ec92f0f479911017d861c4433f359c5f57c7c31`.
It used the same native host digest above. Chromium 159.0.8154.6 invoked
`travel.case_summary` through the authenticated SDK gateway. Execution
`local-71334-1797332009712863000` completed at revision 2 and returned case
`TRIP1`, raw status `awaiting_choice` and displayed status
“Awaiting your choice”. The earlier real signed `open_case` invocation
created and committed `TRIP1` in SQLite before the final browser run.

The gateway browser test passed at source/test head `9e867e8` with the
reused signed SQLite fixture and test-only shell. It captured eight
light/dark screenshots at 1440, 1024, 390 and 320 CSS px. Named regions,
heading and definition-list semantics, keyboard activation and visible
focus, text contrast and width reflow checks passed. An in-place read with
an invalid credential returned HTTP 401, displayed an accessible alert
and hid the previous record. The earlier working browser baseline and
final capture differ only in the expected status label and button focus
ring. This is the thin compiler slice review. The full shell, rich state
gallery and nested component visual qualification are tracked under RD-8.

The local evidence directory is
`target/rd-3-recovery/rd3-signed-browser-final` in the original workspace.
The tested bundle SHA-256 is
`caba03947e0d8fed51aff31e1511ba46fc06fe860b25f35243b2e29534ecdf92`.
The signed descriptor is supplied to that bundle as data. The browser
report SHA-256 is
`3c9a8f2aa559edfdb44ef8af9ef705337808276f3657bfe0726a4c1be4d24c52`.
The screenshot difference report SHA-256 is
`9bc5f8bea76e6126bb77b91c28eacb29e187da57e97865337bd5810d152fbe7d`.

```sh
FASTGENTIC_CLI=/path/to/fastgentic \
PLAYWRIGHT_CHROMIUM_EXECUTABLE=/path/to/chrome-headless-shell \
node sdk/tests/signed-record-browser.mjs \
  /path/to/workspace-profile /path/to/signed-export.json \
  /path/to/browser-scenario.json /path/to/evidence
```

The default Chromium executable expected by the installed Playwright version
was missing. The recorded browser executable was already installed locally.
The follow-up browser run uses that executable explicitly.

### Local acceptance

The owner approved the reviewed desktop and mobile images on 15 December 2026.
The independent technical reviewer approved the exact implementation and test
head `9e867e8cfb6da31f32bd49755a0b2bd4bbf94a6947f84db20fc1811da40c4d5d`.
The brief is archived for the local batch. Hosted checks and protected landing
remain separate operations. The signed thin slice and its handoff to the
shared catalogue are recorded above.

The ignored local replay kit is under
`target/rd-3-recovery/rd3-travel-proof/replay-kit` in the original workspace.
Its `SHA256SUMS` digest is
`9a000f081333ac6e82dbd1c657a90eb6cc0febb20e49b7dc38e400e327044cde`.
The kit contains signed components, public trust and synthetic seed data,
with no private signer or retained execution database.
