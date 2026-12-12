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

Profiles are currently resolved at adapter startup. Restart explicitly after a
profile change; live profile refresh and dependent-client invalidation are still
acceptance work. Credential values are independently resolved on each authorized
call and follow the tested local secret cache/invalidation policy.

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
