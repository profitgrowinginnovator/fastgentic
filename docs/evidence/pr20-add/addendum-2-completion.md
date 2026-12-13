# PR-20 addendum 2: architecture and contracts acceptance

Completed on 2026-12-13 for the brief's contracts and small real integration
slice. [ADR 0027](../../adr/0027-unified-model-config-secrets.md) records the
existing implementation, migration boundary and actual Rig target decision.
Addenda 4 and 5 remain open; this is not a production deployment or release.

| Brief requirement | Implemented acceptance |
| --- | --- |
| Inspect working model, signing, configuration, identity, SQL and deployment paths | ADR 0027 references actual source/contracts, unchanged Ed25519 semantics, operator-only overlays and staged migration. |
| Test Rig against the actual P3 target | The [pinned probe](../../../spikes/rig-p3/README.md) records actual HTTP/TLS and transport-neutral failures, versions/features, licensing and unavailable component/resource measurements. Native Rig is not represented as P3-compatible. |
| Use the permitted external native Rig boundary when P3 is blocked | A compiled Rust process behind the signed P3 carrier uses authenticated loopback, bounded frames/connections/deadlines and private actor/full-scope/profile/endpoint/credential bindings. Actual signed-worker tests exercise genuine Rig HTTP conversion and durable SQLite effects. |
| Own neutral discovery/request/result, stream, tool and continuation contracts | `provider-contracts::model` and `model::protocol` define versioned DTOs, capability discovery, typed unsupported errors, bounded ordered streams, preserved tool IDs and scoped opaque continuation references. The [protocol record](model-boundary/neutral-protocol.md) states enforcement responsibilities and unavailable modes. No Rig types enter the host ABI. |
| Separate configuration, secret administration/runtime and signing rights | Existing configuration/value-secret contracts, local CLI and real signed provider tests retain exact scope, named-handle authority, metadata-only enumeration, CAS/tombstones and no cross-tenant fallback. Addendum 3's acceptance is separately recorded. |
| Define a working generic envelope-key interface separately from signing | Native `fastgentic.envelope-key@1` implements independent wrap/unwrap/rewrap authority and a real Vault Transit implementation. Existing seal/open/rewrap consume it without changing ciphertext/envelope format or Ed25519 behavior. Signed key-provider transport remains addendum 4 work. |
| Prove authorization and unsupported-mode behavior without credential leakage | Both actual signed model tests cover actor/tenant/profile/token denial, metadata-only discovery with independent operation grants and unsupported streaming without chat downgrade. Existing checks scan worker/provider bytes, journal files, responses and diagnostics for the native fixture credential. Carrier export metadata is static and omits credentials. |
| Document migration and later work precisely | The [configuration guide](../../configuration-and-secrets.md) and ADR preserve existing token files and working pinned model/signing providers, describe explicit import/rollback and record bounds, cache/identity requirements and remaining gates. |

The native local-development process is the minimal adapter permitted by this
brief; its private deployment descriptor is exercised by the real signed tests.
Standalone production descriptor loading, production issuer/assertion delivery,
signed key-provider routing, full restore, advanced executable model modes and
named-profile demo migration remain requirements of addenda 4 and 5.
The native database SDK's isolated callback tests qualify its own composition;
a complete signed-worker production-style integration remains required.

## Actual validation

Apple Silicon macOS, explicit native Rust/Cargo 1.97.0, pinned isolated
`nightly-2026-12-05` P3 toolchain/WASI SDK 34, Rig 0.44.0 and disposable TLS
Vault 1.20.2. Native builds use `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`,
`CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`; local SDK builds select
`PKG_CONFIG=/opt/homebrew/bin/pkg-config` because the ambient MacPorts tool stalled.
These development flags are not release qualification settings.

- Provider contracts: 16 tests passed, including bounded stream state, preserved
  tool IDs, redacted tool arguments, continuation binding and discovery grants.
- Value secrets: 15 library tests passed, including all three generic key
  operations denying unauthorized access before network use.
- Native SDK: 13 tests passed, including actual Rig transport streaming and
  protocol regressions, plus 11 authenticated discovery/unsupported-stream cases
  within the new discovery integration. No model listener connection or credential
  callback occurs during discovery or unsupported streaming.
- Real Vault envelope wrapping, tamper/scope rejection, KEK rewrap/retention and
  token revocation passed in 0.95s. Actual Vault JWT/encrypted-secret rotation into
  genuine Rig HTTP passed in 0.94s; its SQL/identity callbacks are fixtures.
- Actual signed P3 model worker/carrier/native Rig/HTTP/SQLite: two tests passed
  in 128.60s. Actual signed P3 configuration/SQLite: two passed in 125.40s.
- Unchanged signed P3 Ed25519 provider and real Vault regression passed in 15.28s.
- Real P3 model/config provider rebuild and component validation, root/SDK
  all-target Clippy with `-D warnings`, formatting and workflow actionlint passed.
- Both Cargo audits exited 0. Root retains the same four allowed warnings
  (unmaintained chrono and three pinned yanked serde packages); no exception or
  dependency version was added. Both lockfiles are unchanged.

The service-dependent suites are ignored by default and were explicitly selected
with their real local fixtures. Other opt-in suites, live vendors, cloud KMS,
cloud deployment, Windows private-file support and the six-platform website
matrix were not qualified by these runs. The initial sandboxed localhost test
was denied by the OS; the authorized localhost run passed. The initial stable
P3 build lacked `std`; the actual qualified rebuild used the pinned isolated P3
toolchain, with no P1/P2 substitution.

Commands use the owning feature checkout's CLI/adapter/guests and the preserved
qualified SQLite journal/signing fixtures, as in the adjacent signed-model and
addendum-3 records:

```sh
cargo +1.97.0-aarch64-apple-darwin test --locked --offline -p fastgentic-provider-contracts --lib
cargo +1.97.0-aarch64-apple-darwin test --locked --offline -p fastgentic-value-secrets --lib
cargo +1.97.0-aarch64-apple-darwin clippy --locked --offline -p fastgentic -p fastgentic-provider-contracts -p fastgentic-value-secrets -p fastgentic-model-adapter-provider --all-targets -- -D warnings
cargo +1.97.0-aarch64-apple-darwin clippy --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --all-targets -- -D warnings
cargo +1.97.0-aarch64-apple-darwin test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --lib --test discovery_protocol --test native_protocol --test structured_protocol --test database_protocol
cargo +1.97.0-aarch64-apple-darwin test --locked --offline --manifest-path spikes/rig-p3/Cargo.toml --features http-tls --test database_vault_protocol -- --ignored --nocapture
cargo +1.97.0-aarch64-apple-darwin test --locked --offline -p fastgentic-provider-contracts --test signed_model -- --ignored --nocapture --test-threads=1
cargo +1.97.0-aarch64-apple-darwin test --locked --offline -p fastgentic-provider-contracts --test signed_config -- --ignored --nocapture --test-threads=1
cargo +1.97.0-aarch64-apple-darwin test --locked --offline -p fastgentic-value-secrets --test vault real_vault_envelope_tamper_rewrap_retention_and_revocation -- --ignored --nocapture
cargo +1.97.0-aarch64-apple-darwin test --locked --offline -p fastgentic-value-secrets --test vault envelope_operations_preserve_existing_signed_ed25519_provider -- --ignored --nocapture
cargo audit --file Cargo.lock
cargo audit --file spikes/rig-p3/Cargo.lock
```

Raw logs are the adjacent `addendum-2-*.log` files. The native source gate retains
all 110 original input digests and checks the full 121-file current inventory.
The original model, Vault signing, kernel, compiler, host and WIT source remain
unchanged. No new release is published by archiving this brief; the complete
functionality bundle must advance to 0.3.1 and pass release gates before shipping.
