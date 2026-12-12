# Rust packaged-service qualification

On 2026-12-12, the Rust `fastgentic-distribution check-service` command exercised
the actual native macOS ARM64 0.3.0 installer downloaded from main's authenticated
build artifact. This is local native qualification, not a published-release claim.

The check creates a fresh project and cache, replaces PATH with an empty directory,
initializes and builds the signed hello application, starts the local service,
checks its advertised `hello.echo` capability and invokes it through the installed
CLI. It requires a completed receipt containing `{"message":"hello"}`. Owned
processes are cleaned up on success, failure and timeout; Windows uses tree cleanup.

Commands and results (Rust 1.97.0):

```text
cargo fmt --all -- --check
exit 0
cargo test --locked -p fastgentic-distribution --bin fastgentic-distribution
3 passed; 0 failed; exit 0
cargo clippy --locked -p fastgentic-distribution --all-targets -- -D warnings
exit 0
cargo run --locked -p fastgentic-distribution -- check-service /private/tmp/fastgentic-main34-public-house/asset/fastgentic-aarch64-apple-darwin
{"capability":"hello.echo","empty_path":true,"output":{"message":"hello"},"passed":true,"stage":"packaged-service"}
exit 0
```

The native matrix now calls this compiled command instead of
`scripts/distribution/test_packaged_service.py`. The historical helper remains
available for reference. Other Python release paths still require migration.
Windows and other platforms require their native CI results; this local run does
not establish those results or the full website-demo platform matrix.
