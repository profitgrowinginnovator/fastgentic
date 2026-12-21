# 0058 · Decision models as journalled operations

Proposed for independent review · 20 December 2026

A decision is an external inference. A rule that evaluates its recorded answer is deterministic. Placing inference inside CEL would allow a retry to change the result. Use the existing signed call, grant intersection, effect journal and typed projection. Keep decision providers separate from the LLM profile. No new kernel primitive or WIT interface is necessary.

## Authority

The signed decision guest selects a scoped configuration key using its capability name. A grant binds the digest of its sorted JSON value. A policy change requires a matching authorized plan digest. Neither state nor a model selects a URL, secret handle, grant, contract or target. Accept only the configured set of scalar state fields. Validate a single versioned question, model identity and answer before returning a receipt. The carrier defaults to its historical model capability. Separate bindings must name the expected capability explicitly.

Tool arguments use a closed map of bounded scalar fields. Each destination is unique and cannot replace a static field. Dynamic policies require a signed digest grant. Dynamic writes return a proposal under a proposal grant, with no dispatch. A later authorizing flow must check current grants, revision and approval independently. Keep constant bindings for already scoped invocations. A required read can supply an authoritative scalar even when the LLM disagrees. The worker records agreement and suppresses the contradictory answer.

## Providers and confidence

Use Rig's typed TypeSafe client over the bounded transport. Jev choice and score confidence use basis points rounded down. For a statement, a probability of at least one half selects true and the selected label's probability supplies confidence. Use exact model IDs. Confidence is provider-reported and requires use-case evaluation before relying on it. Local structured inference uses Rig's native Ollama chat schema on loopback. It has no trusted confidence. A minimum confidence requirement with no confidence always abstains. The flow can wait for an independent human response. Provider substitution and implicit external fallback are forbidden.

A loopback endpoint is operator controlled. Operators must bind local model tags to verified artifacts and disable cloud forwarding at the daemon. This implementation checks endpoint and model name, and does not attest daemon configuration or weight digests.

## Recovery and rollout

Use the existing attempt and nested effect identifiers. Stored receipts are replayed after authorization. Unknown effects require reconciliation. Keep the 0.44 adapter, its original store and old signed releases available for rollback and in-flight work. Rig 0.47.2 uses a separate continuation format and a separate deployment directory. It requires Rust 1.97.1 or newer. The main build stays on Rust 1.97.0. The candidate uses the isolated PC-01 toolchain. SQL-backed credential delivery rejects decision operations until separately qualified. Existing structured completion remains supported.

The source adapter requires a private loopback binding. Distribution requires the normal signed-engine and installation gates. Never substitute a local build for an approved release binary.

## Explicit local failover

A decision plan may authorize one local Ollama fallback. Its route, profile,
schema binding and model are part of the same plan digest. The signed guest
inherits the exact question, state allowlist, token limit and confidence
threshold. A missing confidence still forces review where a threshold is
configured. The secondary route requires its own grants. A separate
journal entry records the alternative call, and the decision receipt
identifies the selected model and the unavailable primary.

Only an explicit unavailable rejection before dispatch is eligible. The
carrier can report this when the private adapter refuses the TCP connection
before any request bytes are written. The trusted adapter must classify a
failure after attempted dispatch as unknown. No fallback for authorization
denials, invalid output, timeouts, cancellations or unknown effects. No
fallback to an external service. This policy covers decisions from workers
and flows. Chat continuations remain bound to the original provider.
