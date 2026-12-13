# Existing signed Vault Ed25519 regression

Real local TLS Vault 1.20.2 and the unchanged P3 Ed25519 provider passed on
2026-12-13, exit 0, 20.62 seconds. The signed component was loaded by the unchanged
kernel using a disposable fixture trust root. The test resolves the public key,
verifies an actual signature, checks tenant and secret-name authority, rotates
the signing key while retaining the binding's pinned version-1 result, rejects
cross-role signing/decryption and denies the revoked signing token. Envelope
encryption, rewrap and value-token revocation run in the same fixture. No paid
service or production credential is used; the service stops on test exit.

The ordinary workspace build was correctly rejected for P2 entropy imports.
The native Rust build command reproduces the existing isolated signing build's
audited getrandom 0.2.17 P3 entropy branch and existing vault.lock; it does not
change the upstream archive, kernel checks, original provider or workspace lock.
The archive digest is verified before extraction, extraction and inputs are
bounded, output must be new, and subprocesses use the existing deadline and
cancellation controller. All 19 public WASI imports are verified P3-only before
the command reports success. No Python orchestration runs in this path.

The original isolated build uses release optimization. An initial debug test
exhausted its fuel; matching that optimization made the full test pass without
raising its 600-million-fuel/40-second limits. The qualified optimized component
SHA-256 is `14fddde3dec4007059c48055410d3b858769f9a11ddf35bd7e086b025ff40ebc`.

```sh
cargo run --locked --offline -p fastgentic-distribution -- build-vault-signing \
  /path/to/cargo/cache/getrandom-0.2.17.crate /new/private/signing-build
FASTGENTIC_TEST_VAULT=/path/to/vault \
FASTGENTIC_SIGNING_WASM=/new/private/signing-build/target/wasm32-wasip3/release/fastgentic-vault-provider.wasm \
cargo test --locked --offline -p fastgentic-value-secrets --test vault \
  envelope_operations_preserve_existing_signed_ed25519_provider -- --ignored --nocapture
```

Actual transcript: [signed-vault-signing.log](signed-vault-signing.log).
Formatting and Clippy pass; the six external-service tests remain opt-in in the
default test command. This closes the signing regression slice, not runtime
credential integration, multi-instance invalidation or full backup restore.
The [operator plan](../../../demos/value-secrets-operations.md) records those
remaining gates. PR-20-add-4 remains open.
