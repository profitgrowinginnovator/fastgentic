# RD-9 local qualification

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
with synthetic data. The live workspace uses the existing durable journal
observer; it does not interpolate a completed reply into simulated tokens.

## Outstanding acceptance

The milestone remains open for native streamed reply integration and a
qualified upload service. The production composer accepts a host-authorized
attachment callback and an input encoder; the SDK does not issue storage
grants. The manual design acceptance of a working signed embed is separate
from the prototype review.
