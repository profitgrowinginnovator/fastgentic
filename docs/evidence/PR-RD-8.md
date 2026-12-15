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
