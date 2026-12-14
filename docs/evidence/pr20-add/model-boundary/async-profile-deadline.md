# Async profile resolution shares the model deadline

The native authenticated Rig service now accepts an asynchronous profile resolver
as well as asynchronous credential delivery. Existing inline and synchronous
profile/credential entry points remain compatible wrappers. Service token, actor,
full scope and named-profile authority are checked before invoking either lookup.
The refreshed profile still cannot replace the trusted name, scope, endpoint
binding or grant. Its normal profile and request validation runs before lookup of
any model credential.

Profile resolution, credential resolution and actual Rig HTTP inference share one
absolute deadline. Neither a refreshed profile nor a late credential lookup can
start a fresh inference budget. Shortening a profile timeout also applies to time
already spent resolving that profile. A timed-out profile read is a known
pre-dispatch rejection; uncertainty after credential/inference dispatch remains
non-retryable unknown-effect. Dropping the async operation cancels its pending
lookup future. No kernel, compiler, WASM ABI, dependency or old guest source changes.

Actual local validation on 2026-12-13, Rust/Cargo 1.97.0:

- Three native protocol tests passed in 0.66s ([output](async-profile-deadline-protocol.log)).
  Genuine Rig OpenAI-compatible/Ollama regression fixtures remain enabled. The
  authenticated async-profile test covers denied tokens with no lookup, dropped
  pending profile futures, cancelled credential futures, refreshed timeout growth
  and timeout shortening. An actual listening HTTP socket received no connection
  after any lookup exhausted its budget. Wire replies match complete known local
  fixtures rather than accepting arbitrary network-selected fields.
- Both actual signed P3/native Rig/HTTP/SQLite integrations passed in 138.91s
  ([output](async-profile-deadline-signed.log)), retaining real CLI profile changes,
  live removal, secret rotation, independent actor/scope denials, durable uncertainty
  and no retry. The carrier and original grants were unchanged.
- Formatting and all-target native SDK Clippy with warnings denied passed.

This is the native service API for asynchronous profile backends. The current
standalone development binary still uses its qualified private local configuration
and secret backend. Selecting the new signed SQL configuration/encrypted-secret
backend in that binary or the public CLI, and production workload renewal, remain
separate integration work. The four addenda remain open and no new release is
claimed from this slice.
