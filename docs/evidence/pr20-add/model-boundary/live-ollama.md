# Real local Rig Ollama inference

The explicit Unix integration test starts the actual qualified Ollama 0.40.21
executable on an allocated loopback port using the existing verified Gemma3
cache. It uses genuine Rig 0.44.0 Ollama configuration with the generic scoped
profile, no credential, the bounded HTTP transport, a 60-second inference budget
and no transport retries. It requires a nonempty real model response and positive
reported output usage, then terminates its own process group and verifies the
owned listener is gone. It does not contact or stop a user's daemon.

Actual result on 2026-12-12: exit 0, one test passed in 5.28 seconds, four output
tokens reported. Isolated SDK Clippy with all targets and warnings denied passed.
The model reply is deliberately not copied into logs or asserted as fixed text.

```sh
FASTGENTIC_TEST_OLLAMA=/path/to/qualified/ollama \
FASTGENTIC_TEST_MODELS=/path/to/verified/model-cache \
cargo test --manifest-path spikes/rig-p3/Cargo.toml --locked --offline \
  --features http-tls --test live_ollama -- --ignored --nocapture
```

This direct native real-inference test complements the separate real signed P3
worker/native Rig/HTTP/SQLite integration. It does not claim the full prepared
website already uses the new adapter, nor a signed live-inference combination,
streaming/tools/embeddings, cloud support or six-platform website qualification.
