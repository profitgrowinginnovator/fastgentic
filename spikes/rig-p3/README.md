# Rig P3 boundary probe

This is a compatibility experiment, not a production provider. It is an isolated
Cargo workspace so its dependency selection cannot change the frozen kernel,
compiler, host or existing provider locks. `Cargo.lock` pins the tested graph.

Pinned `rig-core = 0.44.0` (MIT), without default features, was tested both with no
additional features and with `http-tls` (`rig-core/reqwest` and `rig-core/rustls`).
The component uses the real `wit/runtime` `application-component` world and the
existing application export build script. No WIT, crypto or dependency patches
were applied. No preview-1 adapter or browser target substitutes for P3.

With the qualified nightly and WASI SDK already installed:

```sh
export RUSTUP_HOME=/private/tmp/fastgentic-p3-qualification/rustup
export WASI_SDK_PATH=/private/tmp/fastgentic-p3-qualification/wasi-sdk-34.0-arm64-macos
export CARGO_TARGET_WASM32_WASIP3_LINKER="$WASI_SDK_PATH/bin/wasm32-wasip3-clang"
export CC_wasm32_wasip3="$CARGO_TARGET_WASM32_WASIP3_LINKER"
export AR_wasm32_wasip3="$WASI_SDK_PATH/bin/llvm-ar"
export RUSTFLAGS=-Clink-self-contained=n
cargo +nightly-2026-12-05-aarch64-apple-darwin build --locked --manifest-path spikes/rig-p3/Cargo.toml --target wasm32-wasip3 --features http-tls
cargo +nightly-2026-12-05-aarch64-apple-darwin build --locked --manifest-path spikes/rig-p3/Cargo.toml --target wasm32-wasip3
```

Actual results on 2026-12-12:

- HTTP/TLS: exit 101, Tokio 1.54.2 rejects the enabled wasm features.
- Transport-neutral: exit 101, `rig-http` 0.44.0 fails E0277 because its error
  variant contains `Box<dyn Error>` while the WASI stream bound requires `Send`.
- Neither produced a linked P3 component. Consequently no candidate component
  imports, byte size, runtime memory use or granted-host execution were qualified.
  The intended world imports `fastgentic:runtime/host`; that is not a measurement
  of an emitted Rig component. There was no successful link to inspect.

The native control passed with the same HTTP/TLS features:

```sh
# In a fresh shell, without the P3 environment overrides above:
PKG_CONFIG=/opt/homebrew/bin/pkg-config cargo run --locked --manifest-path spikes/rig-p3/Cargo.toml --features http-tls
PKG_CONFIG=/opt/homebrew/bin/pkg-config cargo test --locked --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --test native_protocol
```

The local protocol test uses Rig's actual HTTP client and OpenAI request/response
conversion against a deterministic localhost fixture. It checks model routing,
credential headers, response identity/text and credential redaction in serialized
configuration and Debug output. This is not live inference or a signed worker
integration test. A first sandboxed attempt was denied permission to bind a local
socket; the authorized local-socket run passed (1 test, exit 0).

The native debug control executable was 20,840,968 bytes. This is not the final
adapter's production size or a WASM size. Runtime resource limits remain to be
measured. The first native build stalled in the environment's MacPorts pkg-config;
only that owned build was stopped, and the native Homebrew pkg-config run passed.

The native graph includes Rig's HTTP client, Tokio, rustls and AWS-LC. The final
adapter packaging must generate dependency notices and qualify its TLS/root-store
behavior; `rig-core`'s MIT license alone does not cover its entire dependency graph.
See [the boundary ADR](../../docs/adr/0027-unified-model-config-secrets.md).

The native `structured` module now postvalidates ordinary Rig chat as JSON
against a bounded JSON Schema 2020-12 validator. It does not request provider
schema enforcement or extend the signed worker's chat wire protocol. OpenAI-
compatible and Ollama protocol fixtures verify valid output, wrong types,
unexpected properties and malformed JSON while retaining model identity/usage.
Remote/local references, regex/format hooks, excessive schema size/depth and
oversized output trees are refused. See the [actual qualification and remaining
limits](../../docs/evidence/pr20-add/model-boundary/structured-output.md).

The follow-up [native call boundary experiment](../../docs/evidence/pr20-add/model-boundary/native-call-boundary.md)
uses neutral profile/grant/result contracts with actual Rig HTTP calls. It adds
endpoint policy, authorization before credential lookup, deadlines and explicit
response rejection. Its local protocol fixture is not a packaged service or a
signed-worker model route; transport body bounds and service integration remain
required before production use.

The native `database` module now composes named profile resolution, signed
identity/SQL callbacks and fresh Vault JWT credential delivery with genuine Rig
chat under one deadline. Protocol tests exercise live profile changes, credential
rotation, denied identity and bounded lookup time. Read the [qualified scope and
remaining integration work](../../docs/evidence/pr20-add/model-boundary/database-sdk.md)
before using this experimental SDK. Standalone production backend loading,
packaging and a single signed-worker test of the complete composition remain open.

The later signed structured operation is separately capability-gated and uses
operator-installed schema IDs. Both the local native service and signed-database
backend now carry it without granting chat authority. The database backend loads
actual signed SQL/OIDC/key providers and uses fresh profile/secret resolution;
it does not fall back to a startup profile or credential. See the
[source operator guide](../../docs/demos/structured-model-output.md). The earlier
convenience-validator experiment above remains a narrower historical result.

The source SDK's text streaming API now exercises actual Rig SSE decoding with
ordered neutral events, bounded backpressure, cancellation and partial failure.
Only profiles without credential references are enabled; credentialed streaming
returns unsupported before network access. Signed-worker streaming and prepared
demo exposure remain pending. See the
[executed streaming checks](../../docs/evidence/pr20-add/model-boundary/streaming-sdk.md).

## Current source adapter

The sections above retain the original probe's results and limitations. Later
qualified source slices now carry chat, structured output, credentialed text
streaming, embeddings and tool proposals through actual signed P3 boundaries,
including a signed PostgreSQL/OIDC/Vault backend and native process restart.
Use [current operator setup](../../docs/demos/signed-model-backend.md),
[the provider matrix](../../docs/configuration-and-secrets.md#model-provider-capabilities)
and [tool/continuation custody](../../docs/demos/model-tools.md). The public CLI
does not install this source adapter; prepared demo bindings remain compatible.
