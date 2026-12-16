# RD-8 acceptance evidence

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
