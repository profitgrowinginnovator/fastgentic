# PC-13 local lifecycle qualification

Acceptance remains open. The implementation is on `pc/13-lifecycle` at `f8a84064ce793d754a120630ed3c754e4a3ef706d7b02728e84f80c42ad8b12b`, based on the reviewed PC-12 merge candidate `3de2b83`. The local builds inherit the package version from that base. These changes are separate from the 0.5.0 publication.

## Installation and provenance

Apple Silicon, Rust and Cargo 1.97.0, WAC 0.12.0, wasm-tools 1.264.0. The local development installer used the native release-installer crate with an embedded gzip archive containing the debug CLI, the pinned native engines from [run 50812275338](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50812275338), project infrastructure manifests and the registry, local WASM, SQLite WASM and tools from the earlier Mac rehearsal archive. Its stock capability declarations were flow and SOR. The installer test uses an empty PATH, new private cache and temporary project. This qualifies a candidate on the development Mac. Clean machine, signed public installation and cross-platform results remain separate.

| Input | SHA-256 |
| --- | --- |
| Mac rehearsal archive | `6508d9852327d1b5b70f26a1e6874d71bb6b2771aa0ba5f403dafeec738a51da` |
| Compiler | `211d0f75005453d480983d790a170090ab95c1ee347ce6b7faff3ae45f344caa` |
| Host | `ba9680b25cd57a5085b07ae08e9078d664be97b61e7aa6f743e22db8a1380e31` |
| Initial installer | `381aa759af26c5b79d9041988394ac169bfe41a1878f15faf8896cbf5b120c1a` |
| Watch CLI | `9ad8d8e446314835c981d179d6a76f2f9114dee17fb078d4258549d1cc9ae43f` |
| Watch payload | `223387dcddaa55ebfdae5a258af5f77051082185ab73d5fade1ef5b71dccab43` |
| Watch installer | `7d8205435c2d0777ea222d956b4ac1222d8af0ffd4ef6dad6534cd51af3a03dc` |

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --locked -p fastgentic --bin fastgentic --test catalogue_cli -- -D warnings
cargo clippy --locked -p fastgentic-distribution -- -D warnings
cargo test --locked -p fastgentic --bin fastgentic --test catalogue_cli --test local_configuration_cli --test local_values_cli
cargo test --locked -p fastgentic-distribution service_check
target/debug/fastgentic-distribution check-service target/pc13/fastgentic
target/debug/fastgentic-distribution check-service target/pc13/fastgentic-watch --watch
```

Formatting and strict Clippy passed. Three loopback tests initially encountered sandbox permission denials. With sockets enabled all 40 CLI tests passed, including scoped configuration and private values. Both distribution service helper tests passed. The installed service check passed on the initial installer. A bare development executable copied without its private tools failed doctor and init. The release installer supplies the tools.

Follow the [first project and edit walkthrough](../getting-started.md). The signed echo test passed. Rebuilding the 1,055-byte canonical export produced byte-identical WASM. Changing the source while requiring the old lock, requesting an absent capability and appending a byte to the WASM failed respectively with lock mismatch, unknown kind and artifact digest mismatch. Hashes of all three original files matched after rejection.

| Approval | Digest | Observed output |
| --- | --- | --- |
| 1 | `7cf2716b1d0a83fa1bdf1b6ef2540c10c591456c13b6dfcb1de2f35e82ead104` | `{"message":"hello"}` |
| 2 | `b61adfe69441688c82a37c74b670550c6d6b9cde91fd53e8055d13741a2e8062` | `{"reply":"hello"}` |
| 3 | Original digest, both retained | `{"message":"hello"}` |

A preliminary watch build on the same process rejected malformed JSON, continued serving revision 1, rejected a second service owner and then admitted the output edit. One warm invocation during validation took 0.131 seconds. Debug admission took 49,287 ms and rollback took 48,498 ms. These are single observations. Restart with the revised CLI restored approval 3. SQLite contained seven completed records, including the revision 2 execution. No pending waiter was exercised by this test.

The rebuilt watch installer passed the automated empty-PATH test on the final implementation. It reproduced the original component digest, changed the live response, kept the edited response on malformed input, activated revision 3 on rollback and stopped gracefully. Debug admission for revision 2 took 48,482 ms. The final test receipt contained `"passed":true`, `"empty_path":true`, `"watch":true` and `"stopped":true`.

## Operator policy selection

At `92bac3f` the offline policy tool can install an operator-controlled policy selection. Native ingress reads it at startup when configured. The [operational procedure](../operations/authorization.md) describes the trusted directory, key verification and rollout. [ADR 0060](../adr/0060-operator-policy-floor.md) awaits review.

```sh
cargo test --locked -p fastgentic-policy -p fastgentic-ingress --tests
cargo test --locked -p fastgentic-ingress platform_metrics_http -- --ignored
cargo clippy --locked -p fastgentic-policy -p fastgentic-ingress --all-targets -- -D warnings
```

Eleven tests passed and five were opt-in. The loopback metrics test passed separately. The signed gateway replay and its helper, invoice invocation and RD-3 effect fixtures were not run here. Strict Clippy passed. Policy tests covered a conflicting writer, stale revision, changed signing root, interrupted write, corruption and rejection of changed documents at the same revision. A real replica fleet and orchestrator-enforced read-only mount remain unqualified.

## Remaining gates

Qualify the full provider catalogue and Rig adapter, portable seed data, policy revision floors in a deployed environment, application compatibility and changes across all required resource types. Verify waiting work across updates, secret rotation through a running deployment, recovery after a crash, a second application, clean native and cloud-profile installation, and migration retirement. Full shared checks, dependency and migration ledgers and independent review remain open. No downstream acceptance follows from this report.
