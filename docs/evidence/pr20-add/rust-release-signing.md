# Rust release-signing qualification

The native maintainer command now implements release identity preflight and signing
of the six native assets without a Python runner. It accepts the existing two-line
Ed25519 Minisign secret or the existing Keychain hexadecimal representation, validates
the 158-byte packet, sends it over stdin and removes the key environment variable
from the Minisign child. It verifies every signature against the unchanged checked-in
public root before moving signatures into the release directory. No key rotation is
part of this change. Keys are not written to temporary files by the signing command.

Workflow compilation happens in a separate step without release credentials. Only
the compiled executable receives `MINISIGN_SECRET_KEY` in its signing step.

On 2026-12-12, using Rust 1.97.0 and Minisign 2.0.0:

```text
cargo test --locked -p fastgentic-distribution --bin fastgentic-distribution
4 passed; 0 failed; 1 explicitly ignored native-tool test; exit 0
cargo test --locked -p fastgentic-distribution signing::tests::real_signatures_reject_tampering_and_the_wrong_identity -- --ignored --nocapture
1 passed; 0 failed; 0 ignored; exit 0
cargo clippy --locked -p fastgentic-distribution --all-targets -- -D warnings
exit 0
```

The explicit native-tool test generates disposable Ed25519 keys, signs six fixture
files, verifies them with the fixture public key, rejects the actual release root
for that unrelated key, checks that a failed set publishes no signatures and rejects
tampered bytes. Fixture files are signing tests, not qualified native executables.
No production secret is needed for these tests. Hosted release-identity preflight
and signing still have to pass with the provisioned release key.

The first native-tool test used Minisign 2's default key generation, which produced
a different algorithm and correctly failed Ed25519 packet validation. The fixture
now explicitly requests Ed25519 (`-E`); the release identity and validation were
preserved. The final command above passed after that correction.

The workflow's version step also reads the actual CLI version using Cargo metadata
and jq, rather than Python TOML parsing. Locally it returned `0.3.0` (exit 0).
