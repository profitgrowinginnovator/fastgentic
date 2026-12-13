# Live profiles select registered model endpoints

The native development Rig adapter accepts either its compatible single endpoint
binding or an immutable operator-owned registry with 1–16 named entries. Mixed
modes, empty/oversized registries, duplicate names and unknown endpoint references
fail closed. Each URL is validated against that entry's allowlist: no userinfo,
query, fragment, proxy or redirect; plaintext HTTP requires explicit development
mode and a numeric loopback address. Workers still cannot supply URLs in requests.

A protected deployment may contain:

```json
{"endpoint_bindings":[{"name":"remote","url":"https://api.example.com/v1","allowed_authorities":["https://api.example.com:443"]},{"name":"local","url":"http://127.0.0.1:11434","allowed_authorities":["http://127.0.0.1:11434"]}]}
```

This is an illustrative operator configuration, not a qualified live vendor or
remote endpoint. Keep credentials in the separate scoped secret backend, not URLs.
The existing endpoint_url/allowed_authorities pair remains supported when no
registry is present. The private descriptor's schema stays at version 1; unknown
fields and ambiguous endpoint modes are rejected before readiness.

A named profile can change provider, model, registered endpoint binding and scoped
secret reference through configuration. Its name/scope remain fixed to the native
deployment grant. Only registered endpoints and already-granted secret handles are
usable. The shared profile/credential/inference deadline remains enforced. A
credential-free Ollama profile performs no key lookup or Authorization header.
Legacy single-endpoint callers cannot switch to an unregistered binding.

Actual local validation on 2026-12-13, Rust/Cargo 1.97.0, exit 0:

- Four native protocol tests passed in 0.67s ([output](registered-model-endpoints-protocol.log)),
  retaining real Rig OpenAI/Ollama and cancellation/deadline fixtures plus duplicate,
  missing and oversized registry checks. Existing denial tests still prove worker
  URL injection, foreign identity/scope and ungranted references stop before keys
  or HTTP.
- Both actual signed P3/native Rig/HTTP/SQLite integrations passed in 138.82s
  ([output](registered-model-endpoints-signed.log)). The real CLI changed the live
  configured profile from credentialed OpenAI-compatible service to a distinct
  registered Ollama endpoint and model, removing its credential reference. Genuine
  Rig sent the new request to the second listening socket without Authorization
  and returned completed/ollama/updated-model with its expected reply. The adapter
  process stayed running. A separate subsequent HTTP failure produced durable
  unknown-effect and exactly no replay; live/cold profile removal still failed
  closed. The compatible inline/single-endpoint case also passed.
- Formatting and all-target SDK/contract Clippy with warnings denied passed.

The HTTP services are explicit deterministic fixtures implementing real protocols,
not live inference or a paid vendor. Separate real Ollama qualification remains in
its own record. Production backend selection and demo migration remain open; this
slice does not archive an addendum or publish a release.
