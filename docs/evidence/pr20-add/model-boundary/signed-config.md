# Signed configuration-read slice

On 2026-12-12, the actual P3 config provider and generic signed worker fixture were
built with the pinned nightly/SDK using the same environment as the Rig probe:

```text
cargo +nightly-2026-12-05-aarch64-apple-darwin build --locked -p fastgentic-config-provider -p fastgentic-kernel-fixture --target wasm32-wasip3
exit 0
wasm-tools validate --features cm-async,cm-async-stackful,cm-more-async-builtins target/wasm32-wasip3/debug/fastgentic-config-provider.wasm
exit 0
```

The debug provider is 4,539,251 bytes, SHA-256
`cef247daa31c5bd2ff046a1eac3d53aacd55dc50978aefeb2d02d6f0044cc375`.
Its inspected component world imports only WASI 0.3.0 interfaces plus the existing
Fastgentic runtime types; it exports the existing application ABI and WASI 0.3.0
run interface. There is no preview-1 adapter. This is not a Rig P3 success.

```sh
CARGO_BUILD_JOBS=2 \
CARGO_TARGET_DIR=/Users/maarten/Documents/GitHub/fastgentic/fastgentic/target \
FASTGENTIC_CONFIG_GUESTS=/private/tmp/fastgentic-model-config-bundle/target/wasm32-wasip3/debug \
FASTGENTIC_CONFIG_STORE_WASM=/Users/maarten/Documents/GitHub/fastgentic/fastgentic/target/pr-05/local.wasm \
cargo test --locked -p fastgentic-provider-contracts --test signed_config -- --ignored --nocapture
```

Result: **1 passed, 0 failed, 0 ignored, exit 0**, 89.90 seconds. This explicitly
invoked integration test is ignored in default prerequisite-free test runs. The
store is the existing real composed local infrastructure and SQLite provider,
signed into the isolated test kernel with a new private test state directory.
The worker, config provider and journal all use real WASM; no provider is mocked.

The test resolves a tenant's model-profile name, excludes another firm's record,
rejects actor/key/tenant mismatches, rejects scope injection and unsupported signing
operations, then observes a version-2 tombstone. Typed rejected replies have no
resolution/value. The kernel's depth/journal and unknown-effect rules are retained.

The first fixture lacked a journal and correctly received Denied. A subsequent
fresh fixture encoded ConfigState incorrectly and failed with UnknownEffect. No
uncertain case was retried. The corrected fixture uses the actual nested record
format and explicit known read-only rejection replies; its independent fresh
database passed. These results do not qualify model inference, value-secret
storage, a cache, configuration administration, Vault or live cloud deployment.

Three isolated contract tests passed for precedence/tombstones, authorization and
ambiguity/secret-designated fields. Clippy with `-D warnings` and formatting passed.
No kernel, compiler, host, frozen contracts or global WIT source was changed.
