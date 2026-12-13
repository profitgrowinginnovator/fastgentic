# Model output safety guards

The native model boundary rejects a current credential echoed through JSON
escape sequences, including object keys. The check runs while the scoped
credential is available, after the real Rig response is decoded. Traversal is
bounded to 4096 nodes and fails closed when that budget is exhausted.

Structured schemas and outputs also reject numeric lexemes over 128 characters,
non-finite numeric ranges and exponents outside -308 through 308 before schema
validation. This bounds arbitrary-precision arithmetic without replacing the
original JSON value with a floating-point approximation.

Validation used Rust/Cargo 1.97.0, the locked native SDK dependency graph and
`CARGO_INCREMENTAL=0`:

```sh
cargo clippy --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --all-targets -- -D warnings
CARGO_BUILD_JOBS=2 cargo test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --lib --test native_protocol --test structured_protocol
```

Both commands exited 0. Five unit tests, four native protocol tests and one
structured protocol test passed. The OpenAI protocol test includes two real Rig
HTTP responses whose escaped credential appears in a JSON value or key; both
are rejected. Numeric limits are covered by unit tests, including a permitted
`1e308` control. No paid inference was used. These checks do not qualify a new
signed structured-output protocol or complete the remaining model addendum.

Logs: [protocols](output-safety-guards-protocol.log) and
[Clippy](output-safety-guards-clippy.log).

An additional focused structured protocol run also exited 0: twelve genuine
Rig HTTP calls across the two provider dialects now include positive and
negative exponents of magnitude 100000000. Both are rejected with `Exhausted`
before schema evaluation, rather than reported as an ordinary schema mismatch.
The same focused command completed its one integration test in 0.03s; see
[numeric protocol regression](output-safety-numeric-protocol.log).
