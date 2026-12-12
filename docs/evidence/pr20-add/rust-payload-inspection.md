# Rust payload and image inspection

The maintainer command uses Ruff parser/AST **0.0.22**, compatible with the pinned
Rust **1.97.0**, without a Python interpreter or Python initialization ABI. It keeps
the legacy artifact gate and adds bounded image spooling and strict metadata checks.

Results on 2026-12-12:

```text
cargo test --locked -p fastgentic-distribution --bin fastgentic-distribution
14 passed; 0 failed; 1 explicitly ignored native signing-tool test; exit 0
cargo clippy --locked -p fastgentic-distribution --all-targets -- -D warnings
exit 0
cargo run --locked -p fastgentic-distribution -- inspect-payload archive /private/tmp/fastgentic-qualified-main046-payload.tar.gz --embedded-in /private/tmp/fastgentic-main34-public-house/asset/fastgentic-aarch64-apple-darwin
passed; 174569698 expanded bytes; exit 0
cargo run --locked -p fastgentic-distribution -- inspect-payload image /private/tmp/fastgentic-rust-inspector-distroless.tar
passed; 26758708 expanded bytes; exit 0
cargo audit --no-fetch --no-yanked --json
1641 advisory snapshot; 0 known vulnerabilities; exit 0
```

The audit retains the pre-existing chrono unmaintained warning
`RUSTSEC-2026-0543`. The discarded RustPython candidate's six unmaintained Unicode
packages are absent. No advisory suppression was added. Database refresh and yanked
checks were skipped in this local offline audit; hosted fresh security checks remain
required.

The archive was extracted with a compiled Rust utility from the actual authenticated
main046 installer build artifact, then verified byte-for-byte embedded by the new
gate. Archive SHA-256:
`6f3d5f697fa4c53c7ed2d5a1427e78ade709c4ff0d42e8e89eb0578996b50473`.
The real Docker-save archive was exported with native Podman from the isolated
qualification VM's existing pinned distroless base; it is not a final Fastgentic
image execution test. Archive SHA-256:
`bb12c4dc2669dfedabbcf143375a83d9019e25f1e1cc44846ffde717f3c10369`.

Six inspector tests cover renamed Python/shebang/ABI/bytecode, newer syntax and
Latin-1 source, nested ZIP/gzip/tar, hidden image layers, compressed licence data,
frontend JavaScript, exact embedding and malformed image command metadata. The
real signing-tool test remains explicitly separate and has already passed with
disposable Ed25519 keys. Native Linux container execution and all six native
targets must pass again after this switch; no cross-compilation result is claimed
as native execution.
