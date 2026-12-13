# Existing signed identity gates native value reads

The native resolver can now invoke the existing signed `local.identity@1`
provider before every value access, including encrypted cache hits. It requests
one exact scoped value-read permission and validates the returned public lease:
contract version, actor, tenant, bounded grants and expiry. Permission identifiers
use domain-separated SHA-256 of the canonical scope/name tuple so all four scope
dimensions and a 128-byte name fit the existing 256-byte grant limit. Knowing the
identifier grants no authority; the signed provider intersects verified claims
and the deployment's permitted grants.

The lease checks both wall-clock expiry and its original monotonic deadline.
It is checked before resolving a secret token and again before returning the
zeroizing plaintext buffer. Expired or revoked identity cannot fall back to a
cached credential. The identity callback must call the trusted signed route
fresh; it must never accept a worker-supplied projection. Existing lower-level
native APIs continue to require a trusted caller that enforces identity delivery.

Actual local qualification on 2026-12-13 passed, exit 0, 135.58 seconds. It used
real Vault 1.20.2 TLS, Vault-issued OIDC tokens and a subject-bound session, the
unchanged actual signed P3 identity provider, actual signed SQL/worker components,
unchanged kernel and real SQLite journal. It checked:

- An authorized scoped value read through the signed identity route.
- A real one-second OIDC token expiring, with denial before SQL or Vault secret
  lookup despite an already populated encrypted cache.
- A newly issued and privately delivered identity token restoring access.
- Actual Vault session revocation denying further reads before SQL/secret lookup.
- The complete existing encryption, two-process cache, CAS/rewrap/tombstone/audit
  and persisted-plaintext checks remaining enabled.

The first fixture registration was correctly rejected because the direct signed
bootstrap mount lacked an explicit `fs:` scope. The fixture now grants only its
read-only private `fs:identity` directory. No kernel policy or frozen identity
provider was changed. The private fixture uses disposable userpass bootstrap;
it does not require a production identity or paid service.

The Rust `build-identity` command reproduces the existing isolated provider's
original lock and audited getrandom P3 setup. Its actual build passed in 25.50
seconds, with all 19 public WASI imports P3-only; component SHA-256:
`fd212b4ebcac5035744544997bf4ecb3161958f29ecfe19ea5ca375ce96dcf24`.
The compatible `build-vault-signing` command remains available. Both preserve
the existing workspace dependency versions and frozen source digests.

```sh
cargo run --locked --offline -p fastgentic-distribution -- build-identity \
  /path/to/cargo/cache/getrandom-0.2.17.crate /new/private/identity-build
FASTGENTIC_TEST_VAULT=/path/to/vault \
FASTGENTIC_IDENTITY_WASM=/new/private/identity-build/target/wasm32-wasip3/release/fastgentic-identity-provider.wasm \
FASTGENTIC_SQL_STORE_WASM=/path/to/actual/sqlite-provider.wasm \
FASTGENTIC_MODEL_GUESTS=/path/to/actual/p3/worker-directory \
FASTGENTIC_CONFIG_STORE_WASM=/path/to/actual/sqlite-infrastructure.wasm \
cargo test --locked --offline -p fastgentic-value-secrets --test vault \
  signed_oidc_identity_gates_cached_value_reads_expiry_refresh_and_revocation \
  -- --ignored --nocapture
```

[Actual integration transcript](signed-runtime-identity.log). Seven isolated unit
tests and all-target Clippy pass. The real test is opt-in in the default suite.
This qualifies fresh signed identity checks and delivery of refreshed tokens;
automatic production workload login/renewal, public CLI/model backend selection,
configurable outage policy, cloud KMS and complete backup recovery remain open.
PR-20-add-4 stays in prs; no deployed production service is inferred.
