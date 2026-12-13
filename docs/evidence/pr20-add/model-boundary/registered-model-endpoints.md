# Live profiles select registered model endpoints

The native development Rig adapter accepts either its compatible single endpoint
binding or an immutable operator-owned registry with 1–16 named entries. Each registered entry
binds its provider and the exact credential handles it may receive; anonymous
access must be explicitly allowed. Mixed
modes, empty/oversized registries, duplicate names and unknown endpoint references
fail closed. Each URL is validated against that entry's allowlist: no userinfo,
query, fragment, proxy or redirect; plaintext HTTP requires explicit development
mode and a numeric loopback address. Workers still cannot supply URLs in requests.

A protected deployment may contain:

```json
{"schema_version":2,"endpoint_bindings":[{"name":"remote","provider":"openai-compatible","secret_handles":["provider-key"],"allow_anonymous":false,"url":"https://api.example.com/v1","allowed_authorities":["https://api.example.com:443"]},{"name":"local","provider":"ollama","secret_handles":[],"allow_anonymous":true,"url":"http://127.0.0.1:11434","allowed_authorities":["http://127.0.0.1:11434"]}]}
```

This is an illustrative operator configuration, not a qualified live vendor or
remote endpoint. Keep credentials in the separate scoped secret backend, not URLs.
The existing endpoint_url/allowed_authorities pair remains supported when no
registry is present. That legacy descriptor remains schema 1. Registries use
private deployment descriptor schema 2, with explicit provider and credential
policies. The model profile and worker wire protocol remain schema 1. Prototype
schema-1 registry files require an explicit operator upgrade; the adapter rejects
them before readiness and never rewrites files or case data automatically.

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

## Endpoint-specific credential authority — 2026-12-13

A profile's global service grant is necessary but not sufficient to select a
credential: its endpoint must also permit that handle and provider. Anonymous
endpoints reject credential-bearing profiles. Endpoints requiring authentication
reject missing references. A handle granted for another registered provider cannot
be sent to this endpoint. Checks finish before any credential lookup or HTTP.

Four protocol tests passed in 0.66s ([output](endpoint-credential-policy-protocol.log)).
Sixteen authenticated service scenarios include wrong-provider, credential-to-
anonymous, missing-credential and globally-granted-but-endpoint-denied handles;
these caused no key lookup or HTTP connection. Duplicate/oversized registries and
invalid policy combinations also fail closed. Both actual signed-worker/Rig/
HTTP/SQLite integrations passed in 137.39s ([output](endpoint-credential-policy-signed.log)),
including successful live switching, separate uncertain failure, removal and
compatible legacy descriptors. Formatting and all-target SDK/contract Clippy
passed. No dependency or generic runtime ABI changed.
