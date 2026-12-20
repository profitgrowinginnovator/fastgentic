# PR-RD-10: React Native, REST, MCP and A2A parity

**Status:** Local protocol qualification complete. Signed simulator qualification pending. **Dependencies:** RD-4, RD-7, RD-8, RD-9.

See the [local qualification evidence](../../docs/evidence/PR-RD-10.md).

## Intent

Implement this milestone as part of the product-led redesign, preserving the permanent constitution and the universal delivery contract in the pack README. Inspect the actual checkout and active PRs before changing code; do not assume historical paths or dependencies are current.

## Inspect and reuse

sdk/packages/react-native, client, protocol adapters, examples/federation, mobile tests.

## Implementation

Implement shared logical catalogue with platform renderers, explicit native fallback for editors/signing and negotiated features. Use same authenticated application discovery, invocation, action and durable execution stream through REST/AG-UI, inbound/outbound MCP, A2A tasks, and MCP Apps where supported. Map standard protocol contracts, pin versions and use independent clients; no claim of named assistant support without testing. Ensure MCP Apps catalogue renders generic trees rather than custom offer/date JSX. Preserve opaque task/artifact refs, user intent, identity delegation, cancellation and idempotency. Provide minimal generic integration samples as SDK docs/test clients, not separate business app. Mobile uses platform secure auth, no embedded tokens.

## Mandatory acceptance

Invoke same application capability and read authorised results through independent REST, MCP and A2A clients, web and qualified native runtime; action outcomes consistent, not copied data. Verify cross-tenant denied, protocol downgrade, unsupported UI fallback, cancel/reconnect and role checks. Device/platform qualification explicit; unsupported clients labelled. No custom protocol bridge per example.

## Evidence and cleanup

Record exact commit/ref, commands, tests and actual outcomes (including skipped or failed checks), architecture and security review, before/after complexity and any obsolete files removed or explicitly deferred. For UI-affecting changes provide real browser screenshots, accessibility and responsive checks per DESIGN.md. No mocked execution or screenshot-only implementation counts as end-to-end. Document supported versions and blockers. Do not merge, publish or deploy externally without appropriate owner authorisation. Archive this brief only after acceptance; preserve prior historical evidence and user/business data.
