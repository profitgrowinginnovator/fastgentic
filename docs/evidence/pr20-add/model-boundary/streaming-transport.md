# Native streaming transport qualification

Status: native HTTP transport controls passed on Linux x86-64 and Apple Silicon
macOS. The public signed-worker streaming operation remains unimplemented.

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

## Actual qualification

The hosted [native SDK matrix](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49075222297)
passed on exact code head `b5bf77f0546b2c5b28b2bfd3525a9e1ea64c7b029ecdffdab0c95aaac7c10762`.
Each platform passed formatting, all-target Clippy with warnings denied, four
unit controls, four existing native protocol tests and one structured-output
test. The streaming controls make six genuine Rig calls across both providers:
completion, cancellation and truncation. The first text fragment arrives while
the server is explicitly prevented from finishing; completion retains ordered
text and usage. Consumer cancellation closes the actual HTTP connection, and a
truncated reply never produces a completed `Stop` outcome. Separate real HTTP
controls reject oversized declared/actual responses and an oversized request.

Curated results: [macOS](streaming-macos-ci.log), [Linux](streaming-linux-ci.log).
These are deterministic real-protocol fixtures, not inference or live vendor
qualification. Neutral events, credential-fragment redaction and signed stream
operations are still open acceptance work.

Local `cargo check --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --all-targets`
and corresponding all-target Clippy with warnings denied passed. A prior local
test build exhausted disk before tests ran, also interrupting the active release
runner's browser setup. Generated caches were reclaimed and disk reserve rules
added to AGENTS.md. The actual passing results above came from the hosted native
SDK matrix without competing with the isolated local release runner. Original package versions/checksums, frozen
guest inputs and Root Cargo.lock remain unchanged; only an already pinned
`futures-util` dependency is declared directly.
