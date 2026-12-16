# RD-8 acceptance evidence

**Accepted locally on 16 December 2026.** The owner approved the web
design in commit `dcc1faf`. iOS and Android device qualification remains
deferred to GitHub testing as agreed.

Status is in progress.

## First catalogue batch

The signed presentation route accepts `fastgentic.presentation@1`. An
omitted version continues to use the existing signed presentation format.
The compiler and browser enforce nested layout, supported component props,
row dimensions and document size. The React and React Native renderers use
the same SDK validation function. The first batch adds Stack, Grid, Card,
Heading, StatusBadge and the existing RecordTable to the nested catalogue,
alongside Answer and RecordDetail.

Web embeds can import `@fastgentic/react/presentation.css` for the shared
tokens. Signed specs can select a light, dark or system appearance and one
of two approved accents. CSS grid responds to the available component
width. React Native uses platform text and view primitives and presents
table rows as labelled values in reading order. Native mutation controls
and device screenshots are still pending.

The renderer preserves the RD-7 action contract. A display patch may update
existing text or a table cell. It cannot change action declarations or node
identity. Mutation references still come from the authenticated gateway.

Implementation follows the existing pinned Vercel JSON-render 0.23.2
`Renderer` and `applySpecPatch` APIs.
[Upstream React renderer documentation](https://github.com/vercel-labs/json-render/tree/main/packages/react)

The full gallery, remaining approved component batches, real table, form and
signing interactions, accessibility matrix and human design review remain
open.

## First-batch qualification

Implementation commit `0eaa62b` passed independent review. All 59 SDK tests,
the Rust presentation contract test, compiler and contracts Clippy, and
formatting checks passed. The Native SDK built with the shared validation
contract. Device testing could not run on this checkout because
`xcrun simctl` is unavailable.

Two actual signed WASI P3 definitions rendered the same record and table
in different orders on the unchanged local gateway, browser bundle and
stylesheet. The second definition selected the teal theme accent. An
authorized reviewer approved the execution in Chromium, and a signed
output binding updated the displayed decision in the record and table.
The test also rejected a stale action reference and a raw delivery for
the protected subscription.

Playwright verified keyboard focus and activation, accessible names and
320 px reflow. The run captured light and dark screenshots at 1440×900,
1024×768 and 390×844, plus 320 px light mode and the updated card.
This is first-batch browser evidence. Full accessibility and human design
acceptance remain open.

| Artifact | SHA-256 |
| --- | --- |
| Signed definition v1 | `5abcdcab37475886465524ebb9be4c485ffce9d8283a6a03c7a3ff783f16a795` |
| Signed definition v2 | `a6cdb63e0cc58cee3de3339a436309621fcef6f3a33672fee9b5601804830140` |
| Gateway | `472efdcfb1db87f5b79b614f753d670aad9472ace7e8cf50dd41212775a9994c` |
| Browser bundle | `49158b72daac810d7a2e8624deb3121172b1bf65e6e6c8eb91bfe0524f6ca1b3` |
| Stylesheet | `1269046f1ba7c79418948d285a2c5dd4eedc33d671ed5a3df22e37a40bf373bc` |

The original checkout keeps the report and screenshots in
`target/rd-3-recovery/rd8-first-catalogue`. The input JSON and Chromium
qualification scripts are in `target/rd-3-recovery/rd8-qualification`.

## Analytics and feedback batch

Implementation commit `4bc558c` adds BarChart, KPI and presentation feedback
states to the same signed catalogue. The chart exposes source values as
text on web and Native. The review found that locale-default rounding
could display a valid fractional value as zero. Both renderers now preserve
the supplied numeric value and the SDK test covers 0.0004. All 60 SDK tests
and compiler Clippy passed.

The signed browser run activated a JSON definition containing the chart,
KPI and empty state using the same frontend and gateway as the previous
definition in that run. It verified accessible chart labels and values,
compact reflow, and the existing reviewer approval round trip.

| Artifact | SHA-256 |
| --- | --- |
| Signed application v2 | `fe9f674e556e5e0b0b457f43ba514ed9bb1fe00afd286ec80f039b3cc9b77040` |
| Unchanged gateway | `472efdcfb1db87f5b79b614f753d670aad9472ace7e8cf50dd41212775a9994c` |
| Browser bundle | `186378d7db7466fe892f4f96182c76228f8c580cb9ce508c886f47315cb12358` |
| Stylesheet | `d155dd7e2b373bf431ded149f79fb5a3c5435a4e38901f6602f2097c13258654` |

The original checkout holds the final run and screenshots in
`target/rd-3-recovery/rd8-analytics`. The fixture uses synthetic signed
values and exercises the empty-state presentation. The remaining feedback
states, forms, signing and full gallery still require qualification.

## Nested actions, confirmation and gallery

Implementation commit `bda08ea` adds signed ActionButton placement and
Accordion. A placed action renders only when the gateway offers its ID.
Duplicate IDs or references fail closed. Signed handlers are stripped
before rendering. Older views without placement continue to show their
offered actions in the footer.

A signed confirmation form gates the fixed approval action in the browser.
The form submits only the existing opaque action reference. It resets its
checkbox when the offer reference, label, or confirmation text changes.
Native renders the information and uses its existing read-only action
fallback. Independent review verified the offer and confirmation changes.

The signed Chromium run used two actual WASI P3 releases. The mounted
Accordion stayed open while an authorized approval patched the decision
in the record and table. An unchecked confirmation left the execution
waiting. Checking it submitted the signed approval, and replay was denied.
The compiler also rejected an ActionButton handler with a caller-supplied
payload. All 61 SDK tests passed.

`cd sdk && npm run gallery && npm run gallery:check` builds and checks the
reusable fixture gallery. Chromium passed keyboard focus, themes, reflow,
chart labels, confirmation reset on offer reissue, and the explicitly
synthetic fixture action at 1440×900, 1024×768, 390×844 and 320×844.
The gallery covers all components currently available in the signed
renderer. The broader catalogue, paged table interactions, variable-input
form submissions, signing, device and human design reviews remain open.

| Signed browser artifact | SHA-256 |
| --- | --- |
| Application v1 | `2705ce10d080460f5a6a3c1678caec89a11b06c67be3503bcf750f2754397313` |
| Application v2 | `2f760b623cba13981fa391f298427f4f2c7e0a27cea76a634d2898cfc55d86f0` |
| Gateway | `472efdcfb1db87f5b79b614f753d670aad9472ace7e8cf50dd41212775a9994c` |
| Browser bundle | `a777e82b11caac4ed4605ec372d1baa6ad13cd9fb9e49ce0f6e7b4e5c5ebfa21` |
| Stylesheet | `85272e686b92e054b539f531d8a97231fb228fc7eacc9367f5312b129b0c740b` |

Evidence is under `target/rd-3-recovery/rd8-actions` and
`target/rd-3-recovery/rd8-gallery` in the original checkout.

## Closure check

The gallery now exercises a long unbroken reference inside an expanded
disclosure. Chromium verified page reflow and at least 4.5:1 contrast for
sampled presentation surfaces, badges, feedback text and enabled buttons
in light and dark at 1440, 1024, 390 and 320 CSS pixels. These checks cover
the sampled gallery elements.

The fixed approval form has a signed round trip. Variable-input forms,
server-paged table actions and a signing round trip remain open. The
workforce peer-approval endpoint attests to a reviewed document revision.
A separate signing workflow and verifiable receipt still require
qualification. This checkout has neither `simctl` nor `adb` available
for the required Native device captures. The full visual design review
remains open.

## Variable-input form

Commit `3f42a44` qualified a signed review note through Chromium, the local
gateway and the signed WASI P3 flow. The reviewer submitted text alongside the
fixed approval. The flow persisted the text in its output after the approval.
The older fixed-action release also completed. The gateway rejected missing,
blank, oversized and caller-supplied payloads before delivery. It rejected
replay after delivery. The signed declaration bounds the input size and
reserves the fixed payload fields.

The run passed all 61 SDK tests and both Rust presentation contract tests.
The signed browser log and screenshots are under
`target/rd-3-recovery/rd8-form`. The tested gateway digest was
`bf5abc83004b3e50e0aeae266f2f254827d01ddeef64caaafeaa15302afab890`
and the signed form application digest was
`99588e7ac3b8c506187019c7e384f3eed1d01c31ed3080479826e64e2c194a90`.

The owner deferred iOS and Android device runs until GitHub testing.

## Interactive catalogue prototype

The local prototype uses the shared renderer and synthetic fixture data.
It lets reviewers edit the presentation JSON, apply a valid definition,
switch appearance, and exercise a fixture approval. Chromium verified a
visible heading change, rejection of an unsupported node, and retention
of the last valid view at 1440, 1024, 390 and 320 CSS pixels.

Open `target/rd-3-recovery/rd8-prototype/index.html` in the original
checkout. The adjacent ZIP bundles the HTML, stylesheet and script for
offline use. This prototype has no backend signing or paging connection.

## Server-paged conversation table

Commit `4d8edf7` adds ConversationTable to the signed catalogue. The
embedding app supplies the authorized conversation ID, containing release
digest and account session generation. The renderer uses the existing
authenticated conversation API and checks every returned page against
the expected release digest.

The signed Chromium fixture created 17 turns and verified Next and
Previous using actual server cursors. It also injected a forward-page
failure and a mismatched release digest, then verified recovery without
showing the rejected page. All 61 SDK tests passed. The recorded run is
`target/rd-3-recovery/rd8-paging/final.log`. This qualifies read-only
conversation paging. General business-table paging, signing and final
design acceptance remain open.

## Browser signing sandbox

The catalogue gallery now renders a confirmation step for a sample
document. The browser computes the document's SHA-256 digest and uses a
temporary P-256 key to sign the digest and fixture intent. The editable
receipt carries the signature and public key. Verification imports that
public key and checks the signature against the sample document.
The sandbox demonstrates cryptographic verification of a fixture receipt.
Authenticated production signing and durable receipt storage remain open.
[Web Crypto signing](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/sign)
[Web Crypto verification](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/verify)

Chromium verified the original receipt and rejected altered signature
bytes and an altered digest at 1440, 1024, 390 and 320 CSS pixels, in the
gallery run that also captured the light and dark layouts. Screenshots
are under `target/rd-3-recovery/rd8-signing/screenshots` in the original
checkout. The interactive prototype includes the sandbox.

## Signed business paging and authenticated sandbox signing

The shared renderer can request bounded, read-only keyset pages through
the authenticated gateway. The gateway checks the signed capability,
contract and expected release digest before dispatch. The runtime checks
the same capability and digest before persisting the execution. The
records extension projects rows and validates their order before returning
the next cursor. A reusable SDK embedding supplies the authorized page
source. The Native SDK supplies the existing unavailable fallback for this
web interaction pending device qualification.

The authenticated sandbox action displays the exact signed document text.
After the reviewer confirms intent, the browser signs its SHA-256 digest
and action reference using a temporary Ed25519 key. The gateway verifies
the proof before accepting the durable action. The published sandbox
contract uses self-generated keys and the gateway's authenticated actor.
Production signer identity and trust services are outside this sandbox.

An independent local code review checked route pinning, action scope,
revision and replay handling. The interactive gallery uses synthetic
records and passes Chromium checks at 1440, 1024, 390 and 320 pixels in
both themes, including forward and backward paging, editable JSON,
invalid specs, keyboard and sampled contrast.

The full catalogue inventory in CATALOGUE.md includes further work,
including document editing and comparison, Kanban and operations
inspectors. The current gallery reaches the components implemented in this
batch. Full human design acceptance and the agreed Native device runs are
pending.

The live Chromium run passed on the signed WASI P3 releases, including
three business pages and backward navigation, conversation paging and
recovery after an injected page failure, and mixed nested specifications
from two releases using identical frontend bytes. The authenticated
reviewer completed the signing action by confirming intent. The proof
survived durable resume and an independent Node verifier validated the
stored signature. Unauthorized delivery, stale replay, wrong release
digest, invalid cursor and use of a workflow route as a page source were
rejected. The open disclosure survived the server patch in the same
mounted presentation. The active registry advanced to revision 2 in
4,153 ms. An initial fixture run exposed SQLite's file-open requirements.
The passing run used a writable scratch database mount with the query
still constrained to a read-only named statement.

| Artifact | SHA-256 |
|---|---|
| Signed application v1 | `d1b0e7d5fc1780f4296a5193c5e983cd0fc8868d8efefac64055a3fac2734a52` |
| Signed application v2 | `e7e51d74191f3432a41562130ac54fd91447dd7f6a1808495eac79a79c00d7f3` |
| Local gateway | `d622f4743066e1139796032f78ffe1e4f9a3d4376639c2648827778efae3b5c1` |
| Browser bundle | `58bd04b9741958efb3f3c2f8bc567af008407a74b0e6d64746fdfeaf15ad697d` |
| Stylesheet | `4eb980d8e4a65608276fdecf143d24af3ed86a1c9eed52a2373dcc2ca4c8a19e` |

Evidence is under `target/rd-3-recovery/rd8-business` in the original
checkout. The gallery matrix is in `target/rd-3-recovery/rd8-final-gallery`.
The signed browser run used Chromium and Node 24.18.0. Local checks
passed with `cargo fmt --all -- --check`,
`cargo clippy --locked --offline --workspace --all-targets -- -D warnings`,
`cargo test --locked --offline -p fastgentic-contracts -p fastgentic-records --lib`,
`npm test` in `sdk`, `scripts/check-native-boundary.py` with the qualified
P3 tool root, and `scripts/pr13/test_security_boundaries.py`.

Two consecutive gallery runs produced byte-identical screenshots at all
eight viewport and theme combinations. The screenshot checkpoint runs
before generating an ephemeral signing key. Signing and receipt
tampering still run as separate checks in the same browser session.

## Named catalogue expansion

The owner asked to complete the components specified in RD-8 and defer the
rest of CATALOGUE.md. The signed web catalogue now includes the existing
document viewer, comparison and version history, process timeline, risk
assessment, and the execution graph, trace, artifact, protocol and metrics
views. The timeline's legacy entry point reuses the same stage markup as
the nested view without a second JSON-render provider.

A typed source slot from the host embedding supplies data. The schema
allows bounded symbolic slot names and leaf nodes. It rejects arbitrary
file paths, URLs, actions and children. The embedding must obtain data via
the authorized application, execution or operator session. Each map is a
least-privilege allowlist for the current view and principal. Replace it
when the view, execution or session changes. Each kind validates its
own payload again. A mismatched or missing source renders an unavailable
message. Native shares the validator and offers a web fallback.

The gallery runs all these views with synthetic data, including document
changes, stage semantics, graph filtering, and source-slot rejection.
All 63 SDK tests passed, including escape handling and missing or
mismatched source slots. Workspace Clippy with warnings denied passed.
Independent review checked the source-slot boundary and Native fallback.

Chromium passed the desktop, tablet, mobile and compact gallery checks
in both themes. Comparing two screenshot runs gave seven byte-identical
images. The mobile dark replay changed 87 of 1,946,490 pixels (0.0045%),
within the 0.01% criterion used for this run. Both image sets and the
pixel counts are retained. The gallery checks keyboard focus, semantics,
text contrast and horizontal reflow.

The signed browser fixture used the new compiler schema to add a
document viewer to the v2 JSON. A durable workflow step supplied its
document text through the owner's authenticated terminal observation.
Chromium displayed the exact text in the new view while the earlier
review stayed pinned to v1. The same run passed paging, sandbox signing,
replay rejection and disclosure state preservation. The first fixture
run stopped one durable step early. The passing rerun resumed the new
step and checked the final output.

| Expanded run artifact | SHA-256 |
|---|---|
| Signed application v2 | `854d40e123778901b588c5e0fb5a1c2fd5f92064b4d75b7c27fa6c020e1d68ec` |
| Browser bundle before and after activation | `b4e3cd088e995851577ec790842548a8a7232853b1c291090a6df2dae38654ae` |
| Stylesheet before and after activation | `1f784713cbd69c1901cb6d6efa08dfae8dd642d085668569de5e87d0dc48414a` |

Expanded gallery evidence is in `target/rd-3-recovery/rd8-expanded-gallery`,
browser qualification and exact release digests are in
`target/rd-3-recovery/rd8-expanded-live`, and runnable fixtures are in
`target/rd-3-recovery/rd8-qualification/expanded` in the original workspace.
Human visual review remains open. The agreed iOS and Android device
qualification remains scheduled for GitHub testing.

## Shared visual redesign

The shared stylesheet updates layout density, surface hierarchy, controls,
charts, document changes, timelines and feedback in light and dark themes.
The prototype uses a separate gallery shell to navigate the workspace,
signing, feedback and JSON editor. Its cards are composed through the
signed catalogue and use the same component styles as the real browser
workflow. JSON definitions and gateway action contracts retain their
existing shapes.

Chromium verified desktop, tablet, mobile and 320-pixel layouts, sampled
contrast, keyboard focus, the JSON editor, paging and sandbox receipt
handling. The 63 SDK tests passed. The signed workflow also passed with
the new shared styles, including authenticated signing, paging, durable
resume and document rendering. Both signed releases used the same browser
bundle `7aa4a412a3381e9f1d495a21bb5de40c722fd73f2ff1c1a1e65feb25175e4594`
and stylesheet `7f5aee9112bcd759f013a9b57b7f6f2c6421c491b05171f09a37e8a8a7527b27`.

The gallery screenshots and signed browser log are under
`target/rd-3-recovery/rd8-polished-gallery` and
`target/rd-3-recovery/rd8-polished-live`. Two gallery runs produced
identical screenshots at all eight viewport and theme combinations.
The owner approved this revision on 16 December 2026.
