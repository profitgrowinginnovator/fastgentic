# Genuine Rig streaming SDK slice

Executed on Apple Silicon macOS, 2026-12-13, using native Rust 1.97.0, two build
jobs, incremental compilation disabled and dev/test debug information disabled.
This is a source SDK capability slice; it does not complete addendum 5 or enable
streaming through the signed carrier/standalone descriptor yet.

`fastgentic_rig_p3_probe::stream::stream` uses actual pinned Rig 0.44.0 streamed
completion decoding through the existing bounded HTTP transport. A separate
stream grant is required; chat permission is insufficient. Endpoint identity,
no-proxy, no-redirect and no-retry policies are shared with chat. A future-returning
sink applies backpressure under the same absolute deadline, and dropping the
operation drops its model request. Ordered neutral text/terminal events retain
reported usage and distinguish output-limit completion from truncated failure.
No producer task or unbounded queue is added. Raw HTTP bytes, neutral bytes,
event counts and UTF-8 fragment sizes are bounded.

Profiles with a credential reference currently return typed unsupported before
network access. They never fall back to anonymous execution. Credentialed
streaming remains unqualified: ordinary completed-output reflection filtering
must not be presented as safe filtering of already released fragments. Provider
opaque/reasoning/tool events also remain unsupported on this text-only path.

Actual results:

- Five real local HTTP/SSE protocol tests passed in 0.73s. Genuine OpenAI-shaped
  and Ollama Rig conversions preserve ordered fragments, usage and output-limit
  metadata. A truncated response retains prior text then fails without reconnect.
- Cancellation is observed by the real model TCP peer before it sends a terminal
  frame. A backpressured sink is cancelled at its deadline; a failing sink is not
  called again. The excessive-byte test includes multibyte Unicode, enforces
  16-KiB fragments and the 1-MiB transport/content budget, then fails explicitly.
- The broader SDK suite passed 23 tests before the final budget test was added;
  the final focused streaming run passed all five cases, including that addition.
- The shared connection helper's actual signed worker/carrier/native Rig/SQLite
  chat regression passed in 66.21s, including native-only credential isolation,
  denial, outage and no inference retry.
- All-target SDK Clippy `-D warnings`, formatting and workflow Actionlint passed.
  The six-platform SDK workflow now selects the streaming suite explicitly.

Only the provider HTTP protocol is controlled; this is not live vendor inference.
Existing signed routes still report streaming unavailable until their own typed
result/carrier integration passes. A partial or cancelled inference may have
incurred work and charges; it must never reconnect/resubmit automatically.

Follow-up: the signed carrier and schema-3 database process now qualify the same
anonymous text stream through a bounded neutral trace. See the separate
[signed streaming qualification](streaming-signed.md); the SDK-only limits above
describe the preceding slice.
