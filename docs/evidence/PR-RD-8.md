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
