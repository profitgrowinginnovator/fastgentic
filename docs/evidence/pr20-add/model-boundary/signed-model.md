# Signed model carrier and native Rig process

The executable local slice uses the unchanged application P3 world and generic
worker dispatch. `components/providers/model-adapter` is a real P3 component,
not a mock or a Rig WASM compatibility claim. Rig stays in the separate pinned
`spikes/rig-p3` workspace and native `rig-adapter` process.

The signed carrier requires `model:chat`, the named profile, a read-only private
binding and the existing exact `tcp:connect:127.0.0.1:PORT` grant. It constructs
the service envelope from verified actor context and its deployment scope.
The native service authenticates a separate private token and compares actor,
project, environment, application, tenant, profile, capability and secret handle
before resolving a model credential. Worker JSON cannot select any endpoint,
identity or credential. The model key never enters WASM bindings.

Transport is loopback only: 64 authentication bytes, a big-endian u32 length and
strict versioned JSON. Each connection carries one operation. Requests are
bounded at 70 KiB, replies at 1 MiB, request/reply I/O at two seconds, model work
at the profile deadline and concurrent native connections at 16. The native
process owner terminates the process; dropping a connection does not authorize
another model attempt. Model/transport ambiguity after dispatch is an explicit
unknown effect, propagated to the durable worker without automatic replay.

The local process takes one private deployment JSON path. It requires explicit
`local_development:true`, a loopback listen address, a named allowlisted endpoint,
one scoped actor/profile grant, a private service-token file and a separate
native model-key file. Files are bounded, regular, private Unix files; opened
device/inode and permissions must match the inspected file. This is an explicit
qualification binding, not the unified local secret backend or production ACL
support. Windows private-file qualification, cloud/mTLS deployment, release
packaging, full credential lifecycle and zeroization remain pending.

Build the native process:

```sh
cargo build --locked --offline --manifest-path spikes/rig-p3/Cargo.toml \
  --features http-tls --bin rig-adapter
```

Build the carrier with the same isolated nightly/WASI SDK environment used in
[the signed configuration test](signed-config.md), then validate with
`wasm-tools validate --features cm-async,cm-async-stackful,cm-more-async-builtins`.
Native stable Rust alone has no installed P3 standard library; using a native
build is not a substitute.

Actual validation on 2026-12-12:

- Real P3 compile and component validation: exit 0.
- Real native service/Rig HTTP test: exit 0, 0.58 seconds. Nine service requests
  cover denied authentication, endpoint injection, profile, all four scope
  dimensions and actor before the successful call. Eight actual model HTTP
  scenarios retain the deadline, byte-budget, reflection and redirect checks.
- Native service and carrier/contracts/tests Clippy with `-D warnings`: exit 0.
- Actual signed worker, P3 carrier, separate native Rig process, deterministic
  HTTP model and real signed SQLite execution journal: exit 0, 72.95 seconds.
  The model saw exactly two calls: a completed reply with actual reported usage,
  then a provider failure recorded as unknown effect. Denied actor/tenant/profile,
  injected endpoint and wrong service token made no model request. A reflected
  model credential in the provider error body appeared in neither worker
  output/journal nor adapter diagnostics; compiled WASM also excluded it.

The first integration attempt used `tcp:PORT` instead of the host's existing
`tcp:connect:PORT` scope and failed closed. It was corrected in the carrier and
fixture; the host and kernel were unchanged. The passing final regression also
checks a mismatched application in the carrier's private scope binding.

```sh
CARGO_BUILD_JOBS=2 \
CARGO_TARGET_DIR=/Users/maarten/Documents/GitHub/fastgentic/fastgentic/target \
FASTGENTIC_MODEL_GUESTS=/private/tmp/fastgentic-model-config-bundle/target/wasm32-wasip3/debug \
FASTGENTIC_RIG_ADAPTER=/private/tmp/fastgentic-model-config-bundle/spikes/rig-p3/target/debug/rig-adapter \
FASTGENTIC_TEST_CLI=/private/tmp/fastgentic-model-config-bundle/target/debug/fastgentic \
FASTGENTIC_CONFIG_STORE_WASM=/Users/maarten/Documents/GitHub/fastgentic/fastgentic/target/pr-05/local.wasm \
cargo test --locked --offline -p fastgentic-provider-contracts \
  --test signed_model -- --ignored --nocapture
```

This is a deterministic protocol fixture, not a live vendor, Ollama, streaming,
tools, cloud or completed addendum claim. The original model and signing
providers remain supported. All addendum briefs remain open.
