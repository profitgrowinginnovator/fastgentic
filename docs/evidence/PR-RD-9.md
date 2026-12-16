# RD-9 local qualification

**Accepted locally on 16 December 2026.**

## Prototype and SDK

The owner approved the revised prototype layout. The SDK reuses its shared
workspace styles, including the docked composer and compact navigation.
The live React entry point is `FastgenticWebchat`. The standalone embed
build packages the same component and exports `Fastgentic.mountWebchat`
for a plain host page. The host supplies the current authorized conversation
and access-token callback. Changing the session key remounts the workspace,
aborts pending reads, and clears private conversation state.

Conversation pages and signed catalogue views come from the gateway.
The client checks the application digest against the host-supplied thread
binding. An interrupted observer hides its last view and can reconnect.
Ambiguous send failures retain the original request key. The browser uses
the displayed revision for cancellation and resume. In a local signed
run, cancellation exposed a receipt shape mismatch. The host now returns
the SDK's expected fields without returning execution payloads.

`npm test` passed all 63 SDK tests, including the revision-bound resume
request test. The prototype's Chromium checks exercise both fixture
workspaces, the compact layout, attachment display, sample reply controls,
and reflow down to 320 CSS pixels. The prototype implements those behaviours
with synthetic data. The live workspace reads durable journal snapshots.

## Streaming acceptance scope

The local gateway streams the existing signed execution journal over
authenticated NDJSON. The browser receives live execution transitions,
signed view changes and committed replies under the existing owner and
artifact checks. Reconnecting uses the last accepted cursor. The host
implements the streaming requirement using the journal contract in
[ADR 0040](../adr/0040-versioned-execution-observation.md). That contract
keeps transient model token deltas outside the durable journal.

The browser attachment round trip passed with synthetic data. A
production upload profile must enforce its media-type and scanning policy
and choose the storage access boundary.

## Signed browser evidence

In Chromium, the desktop React host displayed the signed invoice view.
The compact embed used the same application bundle to display a separately
compiled and signed service-desk application under a separate test principal.
The service-desk principal was denied access to the invoice execution.
The invoice browser submitted a follow-up, rendered its conversation
history, reconnected after an injected observation denial, and cancelled the
selected execution through the real gateway. The denial was a browser
transport fixture; cross-principal access was rejected by the real gateway.

The browser evidence is under `target/rd-9-live` in the original workspace.
SDK publication was checked with `npm pack --dry-run`. The package includes
the webchat stylesheet, runtime and types. Rust formatting, targeted Clippy,
the native dependency boundary and the four repository security boundary
tests passed. A local independent review identified the history paging,
retry, cancel and revision fencing changes included in this branch.

The fixture sources and command harness are preserved in
`target/rd-9-live/fixtures`. The browser used Node 24.18.0 and the local
Chromium installation. The qualification host was built with
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo build --locked --offline -p fastgentic --bin fastgentic`.
The SQLite provider was built for WASI P3 with the execution-history
feature, and the incident definition was compiled with the local P3
toolchain and tested as a signed release.

The independent reviewer delivered the signed incident acknowledgement.
After a gateway restart, the incident owner read the retained runnable
execution at revision 3 and resumed it from the compact browser embed
with the observed revision in the request. The signed record then
displayed the resulting decision. The served frontend digest stayed
identical across the restart.

| Artifact | SHA-256 |
|---|---|
| Invoice application | `d1b0e7d5fc1780f4296a5193c5e983cd0fc8868d8efefac64055a3fac2734a52` |
| Service desk application | `34f0f7497a1fe363b533a9110413dc43d7384e0975cde7e64abaa949ad42ac90` |
| Gateway | `d893ac6ba728fe27aa8ce249cf0b06cf41ff296a9502d24f08986e07c8d4f44a` |
| Live fixture frontend | `839f9d4be158d9ee8ad8d954517fc1b400fcd91cc040940aaa7e3526a258862f` |

The outcomes are recorded in `final-qualification.log` through the
successful cancellation, and in `restart.log` for the successful
reviewer action and restart qualification. An earlier browser attempt
clicked cancellation before the selected turn had changed. The passing
cancellation check waited for the submitted turn receipt and message.
An earlier incident fixture omitted the signed approval placement and
could not offer the action. The final incident release includes it.

## Itemized invoice and mobile incident

The prototype and signed browser fixtures share the JSON in
`sdk/prototypes/rd9/fixtures`. Invoice INV-2026-1042 includes parties,
dates, the purchase order, three line items, VAT and the amount due.
Incident INC-1048 includes the affected service, severity, customer impact,
current error rate, ownership, recovery timeline and next-shift checks.

Chromium verified the invoice table and amount due, the 390-pixel service
desk layout and recovery timeline, and the signed approval offers for
both applications. The offline prototype checks also passed at 320 and
390 pixels and on desktop. The signed checks are recorded in
`target/rd-9-live/detailed-examples.log`.

| Signed example | SHA-256 |
|---|---|
| Invoice | `ec0dce8b63ebc27f5e35646f5e3e96e45aeb775d38b28daa284587f2b2f251c8` |
| Service desk | `d36be17487c49c7400cb5b4e1abe2d39dc4beff586d593d6c0684c179e05eabd` |

## Invoice rejection

The invoice demo offers separate approval and rejection actions. Rejecting
requires a reason of up to 512 bytes. The signed flow stores that reason
as part of its result and projects it into the invoice's approval details.
The signed gateway rejected a missing reason, whitespace, and an
oversized reason before delivery. Chromium displayed the persisted
reason after resume, and the approval path still completed without
reviewer text. The offline demo also checked both actions.

The updated signed invoice digest is
`5db6b7392302eaee447af538391e1d9eb88507827291924d15198c9a91bf6e30`.
The log and screenshot are `target/rd-9-live/invoice-rejection.log` and
`target/rd-9-live/invoice-rejected.png` in the original workspace.

The invoice uses a primary **Approve invoice** button and a collapsed
**Reject invoice** disclosure that contains the required reason and its
submit button. Both controls still render only when the gateway supplies
the corresponding action. The action emphasis and disclosure label
are optional properties in the shared signed catalogue.

The SDK tests and Chromium prototype checks passed. The signed workflow
again accepted approval and rejected missing, whitespace-only and
oversized rejection reasons. The updated fixture digest is
`eb5193953710f99be3730fe6332aecb95b4ba0cd1ebc901890dd38544e5760f0`.
Evidence is in `target/rd-9-live/invoice-action-design.log`.

## Handoff spacing and design approval

The shared record-detail renderer leaves 14 CSS pixels between its
last detail row and an action. Chromium measured the spacing on the
service-desk handoff at 390 and 320 CSS pixels. The 390-pixel capture
is `target/rd-9-prototype/mobile-handoff.png`.

On 16 December 2026, the owner approved the RD-9 design with this
spacing correction. The prototype check passed after the correction.

## Signed attachment round trip

Chromium selected a file in the real webchat composer. The SDK sent the
bytes through a signed upload capability and verified the receipt's
SHA-256 digest and byte count. The signed capability wrote the bytes
through the composed WASI P3 artifact provider. The harness compared the
stored bytes with the original file. A follow-up sent the verified digest,
and its signed application read the stored artifact and rendered the
reference in the chat. The fixture uses an isolated synthetic mount and
one authorized uploader. A digest identifies content within that mount.
Storage grants define access.

Earlier attempts exposed two preserved boundaries. The workspace
rejects direct invocation of a file-mounted provider. The provider also
requires WAC composition to resolve its imported definition and store.
The passing run used a signed application capability over the composed
provider. Evidence is in `target/rd-9-live/attachment-roundtrip.log` and
`target/rd-9-live/signed-attachment.png`.

The signed fixture digest was
`6c0c81f174d743dffd08a322d5e20c722cfb9978a6d002c35f034a1a421420d1`.
The SDK suite passed all 64 tests.

## Stream transport qualification

The SDK suite passed all 66 tests. Stream coverage includes split
frames, cursor continuity across response windows and older JSON
gateway compatibility. The prototype and signed browser checks
exercise keyboard controls and responsive layout. The owner approved
the shared design after the mobile handoff spacing correction.

The independent review identified two stream-lifecycle requirements.
The final implementation checks the revocable session after acquiring
the read gate and again when a frame is emitted. A bounded producer
and delivery window limits backpressure. The read path remains
observation-only. Rust formatting, CLI and host Clippy, native
dependency and WIT checks, and the four security boundary tests passed.

## Final acceptance run

The browser run on implementation commit `a81d9f2` passed using the same
webchat bundle for the signed invoice and mobile service desk applications.
It verified reconnect after an authorization failure, cancellation by the
owning session, delivery of two execution revisions over one NDJSON response,
logout revocation, and revision-bound resume after restarting the gateway.
The reconnected observer received completion from its last cursor.

| Artifact | SHA-256 |
| --- | --- |
| Invoice | `eb5193953710f99be3730fe6332aecb95b4ba0cd1ebc901890dd38544e5760f0` |
| Service desk | `d36be17487c49c7400cb5b4e1abe2d39dc4beff586d593d6c0684c179e05eabd` |
| Host | `5e9b88fbdb02be19ca2ac442ce1d8843a2bab0f2b261a944fba4c6966efdbf40` |
| Shared webchat bundle | `221e3281c443d215e5059dfc223fa5e7677ddc761eec9f2d3725ead10f9d5a60` |

The SDK suite passed all 66 tests. Rust formatting, locked offline Clippy
for the affected packages and all targets, the native boundary check, and
four security boundary tests passed. The browser transcript and desktop,
mobile and resumed-mobile screenshots are under
`target/rd-9-streaming/verified/` in the owner workspace.
