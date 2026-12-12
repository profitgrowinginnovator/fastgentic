# Neutral native Rig call boundary experiment

The isolated Rig workspace now has an executable chat boundary using real
`rig-core` 0.44.0 and its already-pinned official `rig-reqwest` transport. The lock
adds direct transport and byte-buffer edges and changes no dependency versions. No Greentic
code, alternate model SDK, custom vendor protocol client or crypto patch is used.

The call authorizes actor/full scope/profile/capability/secret handle before
credential resolution. A deployment-owned named endpoint must match the profile.
Its exact scheme/host/port is allowlisted; credentials, query strings, fragments
and unapproved plaintext endpoints are rejected. HTTP requires an explicit
loopback-only development choice. The HTTP client disables inherited proxies,
redirects and retries. A bounded Tokio deadline cancels local request work.
The generic HTTP transport enforces a 1 MiB request and response budget before
Rig decodes the provider response. It checks both declared lengths and actual
chunks, including responses without a content length. Provider error bodies are
replaced with a constant diagnostic; streaming and multipart remain unsupported.

The result uses only the neutral DTO and actual reported token counters/response
ID. Error details and credentials are not returned. Truncated/refused replies,
unapproved tools and unsupported output kinds fail explicitly. Credential
reflection in answer text or response ID fails closed. No tools are executed.

Actual validation on 2026-12-12, exit 0:

- Pinned native build with `http-tls`, without changing the frozen root workspace.
- `cargo clippy --locked --offline --manifest-path spikes/rig-p3/Cargo.toml
  --features http-tls --all-targets -- -D warnings`.
- `cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml
  --features http-tls`: one endpoint-policy unit test and one real HTTP protocol
  integration test passed; integration took 0.58 seconds.
- The actual Rig fixture verifies model routing, credential header, requested
  `max_tokens:64`, reply, response identity and reported usage. A denied handle
  performs no credential lookup. Eight real requests cover ordinary success,
  credential reflection, an unapproved tool call, deadline expiry and redirect
  rejection, oversized declared and undeclared response bodies, and a truncated
  completion; no extra request reaches the redirect trap.

This experiment is not a production model service or a complete signed-worker
model route. Service authentication, signed infrastructure routing, deployment,
packaging and actual value-secret backends remain pending.
The fixture resolver is synchronous and in process; actual backend deadlines,
revocation and memory handling still require qualification. Ollama, streams,
continuations and tool proposals remain separate acceptance work. No live vendor
or inference test is claimed, and all four addenda remain open.
