# Real Vault envelope encryption slice

The native fastgentic-value-secrets crate performs scoped value encryption and
Vault Transit DEK wrapping without changing Ed25519 signing contracts or the
kernel. It is not yet a database backend or public CLI storage option.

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
  -p fastgentic-value-secrets --test vault -- --ignored --nocapture
cargo clippy --locked --offline -p fastgentic-value-secrets --all-targets -- -D warnings
cargo test --locked --offline -p fastgentic-value-secrets
```

Clippy and formatting passed. Two default authority/endpoint tests passed; the
real Vault test remains explicitly opt-in in the default command. Cargo.lock
adds only the new local package and retains every existing dependency version.
Ring 0.17.14 and zeroize 1.9.2 were already pinned and installed.

Still open: signed infrastructure integration with encrypted-only database
routes, real SQLite/PostgreSQL storage and WAL/backup checks, transactional audit,
CAS, two-process invalidation/outages, workload-token refresh/expiry, existing
signed Ed25519 regression and recovery runbook qualification. PR-20-add-4 stays
in prs. No cloud or completed release is advertised.
