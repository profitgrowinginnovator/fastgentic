# Native streaming transport qualification

Status: runtime qualification pending. No public streaming capability is claimed.

The native Rig HTTP transport now supports pull-based response chunks with a
1 MiB request/response budget. It rejects an oversized declared body before
delivery and limits actual cumulative bytes when no length is declared. It
starts no producer task or application queue and adds no reconnect or retry.
Dropping the body drops its underlying response. Caller deadlines, scoped
credentials and neutral stream/result policy are still separate responsibilities.

The added controls exercise genuine Rig OpenAI-compatible and Ollama stream
decoders against explicit localhost SSE fixtures: ordered partial delivery before
the server finishes, cancellation/socket closure, refusal of truncated success,
and declared/actual response bounds. The standalone signed-worker protocol still
supports ordinary chat only. Credential-fragment redaction, neutral stream
events, protected continuations and durable partial/error semantics remain open.

Local `cargo check --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --all-targets`
and corresponding all-target Clippy with warnings denied passed. A prior local
test build exhausted disk before tests ran, also interrupting the active release
runner's browser setup. Generated caches were reclaimed and disk reserve rules
added to AGENTS.md. No passing streaming runtime result is recorded here. The
existing hosted native SDK matrix will run these controls without competing with
the isolated local release runner. Original package versions/checksums, frozen
guest inputs and Root Cargo.lock remain unchanged; only an already pinned
`futures-util` dependency is declared directly.
