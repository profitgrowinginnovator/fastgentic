# Real Vault envelope encryption slice

The native fastgentic-value-secrets crate performs scoped value encryption and
Vault Transit DEK wrapping without changing Ed25519 signing contracts or the
kernel. Ciphertext-only [SQLite](encrypted-records.md) and
[PostgreSQL/WAL](postgres-envelopes.md) profiles now pass through existing signed
SQL providers; public CLI backend selection remains open.

Actual local Vault 1.20.2 TLS dev-service test on 2026-12-12 passed, exit 0, latest
expanded run 1.00 seconds. The fixture creates its own scoped short-lived token,
uses a generated trusted CA, and stops its own service. No production credential
or paid service is used. Checks cover real encrypt/decrypt, metadata name/version
swaps and nonce tampering, distinct value rotation, rewrap to KEK version 2 while
preserving value ciphertext, old-version backup decryption, token revocation,
rejection of the signing API, non-derived or Ed25519 key misuse and untrusted TLS.
The initial associated_data rewrap attempt failed; the qualified implementation
uses the canonical metadata as Vault derivation context and as record AEAD data.

```sh
FASTGENTIC_TEST_VAULT=/path/to/vault cargo test --locked --offline \
  -p fastgentic-value-secrets --test vault \
  real_vault_envelope_tamper_rewrap_retention_and_revocation -- --ignored --nocapture
cargo clippy --locked --offline -p fastgentic-value-secrets --all-targets -- -D warnings
cargo test --locked --offline -p fastgentic-value-secrets
```

Clippy and formatting passed. Two default authority/endpoint tests passed; the
real Vault test remains explicitly opt-in in the default command. Cargo.lock
adds only the new local package and retains every existing dependency version.
Ring 0.17.14 and zeroize 1.9.2 were already pinned and installed.

Signed SQL routes, SQLite/PostgreSQL storage, one WAL segment, transactional
audit, exact CAS and separate immutable-value KEK rewrap now pass the linked
real integration tests. Still open: protected runtime resolver integration,
two-process invalidation/outages, workload-token refresh/expiry and
full backup/recovery qualification. The unchanged
[signed Ed25519 regression](signed-vault-signing.md) now passes.
The [operator recovery plan](../../../demos/value-secrets-operations.md) separates
implemented behavior from remaining deployment and restore gates. PR-20-add-4 stays
in prs. No cloud or completed release is advertised.
