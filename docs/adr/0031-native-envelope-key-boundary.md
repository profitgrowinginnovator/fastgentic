# Native envelope key boundary

Status: real Vault encryption slice qualified; PR-20-add-4 remains incomplete.

Keep DEKs and resolved value secrets inside a native credential boundary, outside
worker JSON and durable execution journals. The concrete value-secrets crate is
not a kernel dependency and does not alter existing Ed25519 resolve/sign routes.
Future signed storage routes carry only encrypted envelopes and metadata; do not
route plaintext wrap/unwrap results through journaled generic dispatch. Integrate
the existing signed infrastructure/database providers before claiming a backend.

For each value revision generate a new 256-bit DEK and 96-bit nonce with ring's
SystemRandom. Encrypt at most 4096 bytes with ring AES-256-GCM. A fresh DEK is used
for exactly one value encryption. Canonical authenticated metadata includes schema,
full project/environment/application/tenant, name, record version and present state.
Store only algorithm/version, nonce, ciphertext, metadata and Vault-wrapped DEK.
The existing versioned value-secret metadata supplies canonical encoding.

Use a distinct non-exportable, non-convergent, derived Vault aes256-gcm96 key.
Check these properties and configured version through the scoped key metadata
route before every operation. The canonical metadata is also Vault's derivation
context. The real service rejected rewrap of the initial associated_data design;
Vault's rewrap API supports derivation context. The revised implementation uses
context for wrapping/rewrap and record AEAD for the actual secret. No encrypted
production records existed and no data migration was performed.

Encryption, decryption and rewrap grants are independent of each other and of
signing authority. Reauthorize before resolving a current short-lived Vault token.
Never put master keys in config/DB. This slice accepts a native token resolver;
workload-identity bootstrap, refresh scheduling and actual expiration integration
still need implementation. Token revocation fails closed in the real fixture.

Rewrap changes only the wrapped DEK/key version; record ciphertext and nonce stay
unchanged. Secret-value rotation creates a new record revision/DEK/ciphertext.
Database envelope revision/CAS, audit, concurrent rewrap and durable recovery are
still required. Keep old key versions for verified records and backups; do not
raise minimum decryption versions or destroy keys before migration/restore tests.
Vault retention and recovery remain independent operational responsibilities.

TLS verification is mandatory outside explicitly enabled literal-loopback HTTP
fixtures. Disable proxies, redirects and automatic retries. Bound each connection
and request, response size and all ciphertext/plaintext fields. Request headers
mark tokens sensitive; typed errors do not export server bodies. Our key/plaintext
buffers and retained JSON copies zeroize where possible. SDK/TLS/allocator copies
and ring's internal key storage have only best-effort lifetime protection.

No cloud KMS implementation, production backend, database/WAL plaintext check,
signed key-provider integration or multi-instance cache consistency is claimed.
See docs/evidence/pr20-add/model-boundary/vault-envelope.md for executed checks.

API reference: https://developer.hashicorp.com/vault/api-docs/secret/transit
