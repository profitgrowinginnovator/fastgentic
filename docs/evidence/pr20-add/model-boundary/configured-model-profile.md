# CLI-managed named model profiles

The native Rig development adapter accepts exactly one inline profile (compatible
with existing fixtures) or profile_config containing project_root, full scope
and a non-secret configuration key. It resolves that key through the same
LocalConfiguration implementation used by fastgentic config and verifies the
profile's full scope before connecting. Missing/removed profiles, mixed sources
and scope mismatches fail closed. Endpoint URL/allowlist and independent runtime
profile/capability/secret-handle grants remain trusted deployment settings.
A profile contains a scoped secret reference, never a credential value.

Example non-secret deployment field:

```json
{"profile_config":{"project_root":"/private/project","scope":{"project":"project","environment":"local","application":"house-buying","tenant":"acme"},"key":"model.review"}}
```

Create the JSON profile with fastgentic config add model.review --value-json
and the usual explicit project/application/tenant/local-development options.
Select provider openai-compatible or ollama, a model name and a deployment-owned
endpoint_binding. Ollama's endpoint is its base daemon URL; Rig's Ollama dialect
adds /v1. OpenAI-compatible endpoints include their configured API base path.
Only declared capabilities are permitted; unsupported tools/streaming remain
explicit errors in this slice.

CLI-managed profiles are resolved at startup and refreshed for each authorized
call, after service-token, actor, full-scope and named-profile checks and before
secret lookup or HTTP. Model changes apply to the running adapter; a removed or
invalid profile fails closed. Profile name and scope cannot change across refresh. With the operator-owned
[endpoint registry](registered-model-endpoints.md), a profile may select a
registered binding; legacy single-endpoint callers retain their original binding.
Endpoint URLs and allowlists remain deployment-owned.
A raw credential-file binding remains tied to its original secret reference;
the scoped LocalSecrets backend can resolve another explicitly granted handle.
Credential values remain independently resolved on each authorized call.

Actual validation on 2026-12-12, exit 0:

- Both inline and real Rust CLI-managed profiles passed signed P3/native
  Rig/HTTP/SQLite integration in 70.63 seconds.
- The extended configured-profile test passed in 70.33 seconds, including removal
  by the real CLI and refusal to start a fresh adapter from the tombstoned profile.
- Genuine Rig OpenAI-compatible and Ollama dialect tests passed together in
  0.59 seconds. The Ollama fixture verifies /v1/chat/completions and no credential
  lookup or Authorization header for a credential-free profile. This is protocol
  qualification, not a claim of real inference through the new Ollama route.
- Isolated SDK and contracts all-target Clippy with warnings denied passed.

The existing pinned model provider remains unchanged. Production adapter
packaging, live Ollama integration, tool/stream/embedding contracts and cloud
secret providers remain open; no completed addendum or release is inferred.

## Live profile refresh — 2026-12-13

Both actual signed P3/native Rig/HTTP/SQLite integrations passed in 140.71 seconds
([output](live-configured-profile.log)). In the configured case, the real Rust CLI
changed model.review from fixture-model to updated-model while the adapter stayed
running; the actual second HTTP request carried updated-model. Removing that
profile with the CLI then produced rejected/invalid-profile without a third HTTP
request. Cold startup from the same tombstone was also refused. Existing secret
removal/restoration, authorization denials, credential non-disclosure and durable
unknown-effect/no-retry checks remain in both cases.

The genuine Rig OpenAI-compatible and Ollama protocol tests passed together in
0.68 seconds ([output](live-configured-profile-protocol.log)). Twelve authenticated
service scenarios verify that eight invalid identity/request cases perform no
profile lookup, and removed profiles, changed endpoint bindings and ungranted
secret references perform no credential lookup or model HTTP. This uses actual
Rig with deterministic protocol fixtures, not live vendor inference. The initial
sandboxed protocol attempt was denied loopback access; the authorized rerun passed.
Formatting and all-target Clippy with warnings denied passed after simplifying a
private return type flagged by Clippy. No lint rule was suppressed.
