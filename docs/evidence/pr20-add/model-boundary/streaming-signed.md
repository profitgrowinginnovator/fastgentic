# Signed streaming model qualification

Executed on Apple Silicon macOS, 2026-12-13, using Rust 1.97.0, the pinned
nightly-2026-12-05/WASI SDK 34.0 P3 toolchain, two build jobs, no incremental
compilation and reduced native dev/test debug information. The configured model
speaks a controlled real HTTP/SSE protocol; Rig conversion and all signed
infrastructure are genuine, with no paid service or production credential.

The neutral signed result is a bounded ordered trace. A completed trace must end
in a completion event; a failed trace must retain its matching terminal failure.
Reordering, mixing stream IDs, missing terminals or relabelling a partial failure
as completion is rejected. The carrier validates this representation before
returning it. A failed trace is unsuccessful domain output, not a completed
answer. The durable operation retains that output and cannot be re-driven into
another inference. Transport ambiguity still becomes non-retryable unknown effect.
The native SDK sink streams incrementally; the signed ABI returns its bounded
trace after termination and does not claim a live browser channel.

Both the deployment ceiling and freshly selected profile must omit a credential
reference for text streaming. Credentialed streaming remains unsupported before
credential resolution, with no anonymous downgrade. Discovery lists it as
available only when that condition and the existing capability grants hold.
Tool/opaque continuation events remain unavailable on this text-only route.
Schema 3 refreshes signed PostgreSQL/OIDC configuration and identity without
consuming an unused model credential or workload assertion. Client disconnect
cancels both pending work and its upstream model connection. No reconnect or
inference retry is added.

Executed checks:

- Actual P3 carrier compile: exit 0, 3.50s; component async validation exit 0.
  SHA-256 `920c25dcfe71a9ffb170cdc2d5ca26838d8a94da2d2f84ac1dbb34af546b3bab`.
- Real signed streaming worker/carrier/native process/SQLite workflow: passed,
  69.36s. Final shared regression: **4 passed, 265.72s**, including existing chat,
  profile/credential rotation and structured output, plus completed and failed
  stream replay conflicts with unchanged inference counts.
- Actual signed stream/PostgreSQL/OIDC and schema-3 process: **1 passed,
  196.02s**. Fresh model/profile rotation, journal replay conflict, revocation
  before SQL, zero unused workload assertions and table/WAL/journal/diagnostic
  plaintext scans passed. A preceding 192.60s attempt reached the process but
  failed a fixture assertion still reading the old chat `text` field; the fixture
  was corrected to inspect stream events. No product fallback was introduced.
- SDK protocol/process suite: **26 passed**, no failures. Seven streaming tests
  cover ordered usage, output limits, truncation, authentication/tenant denial,
  strict endpoint rejection, credentialed-profile refusal, UTF-8/byte bounds,
  sink backpressure/failure and real gateway/HTTP cancellation.
- Neutral contracts: **20 passed**, including failed-trace integrity. SDK and
  carrier/contracts all-target Clippy `-D warnings`, format and Actionlint pass.
- The current guest source inventory has 126 entries; all original 110 remain
  unchanged. Dependency locks, kernel/compiler/host and WIT remain unchanged.

The SDK-only predecessor's hosted matrix passed five platforms; Apple Silicon
was cancelled before any job steps ran. That cancellation is not a code-test pass.
The expanded signed-route head needs its own full hosted checks. Full website
platform support, credentialed streaming, tools, protected continuations,
embeddings and public demo/package migration are not established by this slice.
Addendum 5 remains in `prs/`.

Follow-up: scoped credentialed streams are now qualified separately through the
same signed carrier and schema-3 process. See [credentialed streaming](streaming-credentialed.md).
The credential refusal above records this earlier anonymous-only slice.
