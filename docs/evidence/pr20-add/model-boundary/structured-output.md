# Native structured chat postvalidation

The native Rig SDK's `structured::chat` uses the existing scoped model call and
checks its final text as JSON against an operator-compiled JSON Schema 2020-12
`Schema`. Valid output retains the exact call's profile/provider/model and usage.
Malformed JSON, wrong types and unexpected properties are rejected with typed
errors that expose no raw text or schema. There is no automatic retry.

This is local postvalidation of ordinary chat. No `response_format` is sent and
no arbitrary provider enforcement is claimed. Model execution may already have
incurred cost when output validation fails. Applications must not replay that
call implicitly. The frozen signed-worker chat wire protocol remains unchanged;
the packaged service does not yet expose a structured-output request.

Schemas are bounded to 16 KiB, 512 nodes and depth 32. Reference keywords
(`$ref`, `$dynamicRef`, `$recursiveRef`), `pattern`, `patternProperties` and
`format` are refused, including nested occurrences; no custom retriever or
validation hook is installed. Output inherits the existing 64 KiB text bound
and adds 4096 nodes/depth 32. The one absolute model deadline is checked after
bounded synchronous JSON parsing/validation; it does not promise preemption
inside the validator.

## Actual results

Physical Apple Silicon macOS, Rust/Cargo 1.97.0. Final commands exited 0:

```sh
cargo fmt --manifest-path spikes/rig-p3/Cargo.toml -- --check
cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --lib --test native_protocol --test structured_protocol
cargo clippy --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --all-targets -- -D warnings
cargo build --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --bin rig-adapter
cargo run --locked --offline -p fastgentic-distribution -- check-sources
```

Two unit tests, four existing native protocol tests (0.67s) and the new
structured protocol test (0.03s) passed. The latter performs eight actual Rig
HTTP calls across OpenAI-compatible and Ollama profiles, with each provider's
correct base URL. It checks valid JSON plus wrong-type/additional-property/
malformed-text rejection and retains usage/provider identity. A denied actor
cannot resolve a key or issue HTTP. These are explicit protocol fixtures,
not inference or live paid vendor tests.

After rebuilding the actual native adapter, both existing signed P3 worker /
carrier / Rig / HTTP / SQLite / CLI profile integrations passed in 138.13s:
`cargo test --locked --offline -p fastgentic-provider-contracts --test signed_model -- --ignored --nocapture --test-threads=1`
with the previously qualified guest, journal, CLI and rebuilt adapter paths.
Live profile switching, endpoint credential policy, removal, durable uncertain
failure and no implicit replay remain covered. This regression does not claim
that a structured operation is implemented in the signed protocol.

Results: [protocols](structured-output-protocol.log),
[Clippy](structured-output-clippy.log),
[signed regressions](structured-output-signed-regression.log).

## Dependencies and remaining work

Native-only `jsonschema = 0.65.0` (MIT), without default features and with
arbitrary-precision support, matches the already pinned compiler validator. The
isolated probe lock grows from 251 to 294 packages; every original package
version/source/checksum is retained. Offline resolution initially proposed
unrelated downgrades; they were restored before the final recorded tests. Root
Cargo.lock and all 120 frozen guest input pins are unchanged. No kernel, host,
compiler or existing worker source changed.

The rebuilt native debug adapter is 30,742,016 bytes on this machine. It does not
yet expose this API on its service wire; this is not a production package-size
or memory measurement. Complete packaging/notices, signed structured requests,
stream/cancel/partial failures, tool approval/dedup, protected continuations,
embeddings/index migration and production backend/demo migration remain open.
No additional platform, live cloud support or completed addendum is claimed.
