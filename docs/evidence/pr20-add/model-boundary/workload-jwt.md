# Workload JWT bootstrap for native encrypted reads

The native Vault Transit client now accepts an operator-bound JWT auth mount,
role and maximum lease through `JwtLogin`. `open_with_workload` authorizes the
actor, scope, name and decrypt operation and validates the envelope before
requesting an assertion. Each read obtains a fresh assertion from the trusted
delivery callback, authenticates against real Vault and unwraps with the issued
short-lived token. Neither the assertion nor token enters SQL or worker DTOs.

Sessions have no serialization/debug representation or cache. Lease time is
bounded to the operator maximum, at most 3600 seconds, measured from login start.
Expired sessions refuse token access; Vault still enforces revocation on unwrap.
TLS validation, no proxy/redirect/retry, HTTP timeout and 64 KiB response limits
are inherited from the existing native client. Role/mount identifiers cannot
inject paths. Malformed replies and excessive/zero leases fail closed. JSON and
body copies owned by this code are wiped where possible; HTTP/TLS allocator
copies are outside that best-effort guarantee and are never logged.

## Actual results

Physical Apple Silicon macOS, Rust/Cargo 1.97.0, all commands exited 0:

```sh
cargo fmt --all -- --check
cargo test --locked --offline -p fastgentic-value-secrets --lib
cargo clippy --locked --offline -p fastgentic-value-secrets --all-targets -- -D warnings
FASTGENTIC_TEST_VAULT=/opt/homebrew/bin/vault cargo test --locked --offline -p fastgentic-value-secrets --test vault workload_assertions_ -- --ignored --nocapture --test-threads=1
```

13 unit tests passed. The final actual TLS Vault test passed in 3.28s, eight
unrelated fixture entrypoints filtered out. An earlier pre-hardening run passed
in 3.38s; the recorded final run uses the hardened reply decoder. Results:
[unit](workload-jwt-unit.log), [Clippy](workload-jwt-clippy.log),
[real Vault](workload-jwt-real.log).

The fixture generates a private Ed25519 issuer key in memory and installs its
public key in Vault's actual JWT auth plugin. Vault verifies genuine JWT
signatures, issuer, audience and bound subject. Wrong signature/subject fail;
an unauthorized actor never requests an assertion. A decrypt-only workload
policy successfully unwraps, actual token revocation blocks access, a two-second
session expires conservatively, and a freshly signed assertion restores access.
A missing role refuses bootstrap. Existing real AEAD, tampering, retained-key
rotation and signing-privilege separation checks also pass in this fixture.

The disposable Vault root token provisions test policy only. This is not a live
cloud IdP qualification or a production token-delivery service. Automatic issuer
credential renewal, deployment wiring, signed replaceable key-provider routing,
CLI backend selection and complete backup/restore remain open. The existing
short-lived-token callback and Ed25519 signing contract remain compatible.
