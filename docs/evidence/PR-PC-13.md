# PC-13 local lifecycle qualification

Acceptance remains open for the 0.5.1 qualification candidate. See the
[native engine inventory](#native-engine-inventory-for-051) and the
[remaining acceptance gates](#remaining-acceptance-gates). These rehearsals
do not authorize publication, merging or a live deployment.

The initial implementation was on `pc/13-lifecycle` at `f8a84064ce793d754a120630ed3c754e4a3ef706d7b02728e84f80c42ad8b12b`, based on the reviewed PC-12 merge candidate `3de2b83`. The local builds inherit the package version from that base. These changes are separate from the 0.5.0 publication.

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

## Portable record initialization and update trial

The first manual Invoice trial failed on a version-zero database. After a
manual version-one fixture succeeded, the new initializer created a fresh
database from typed JSON. Its first packaged invocation was denied at the
private save step. No invoice was written. The corrected initializer gives
the local identity the record dependency explicitly declared by a public
entry point and leaves the internal route private.

The development installer used the earlier Mac payload's engines and tools,
a rebuilt release CLI and the new template on an empty PATH and fresh cache.
This is local evidence only. The release packaging jobs still need independent
qualification. SHA-256 digests follow.

| Item | SHA-256 |
| --- | --- |
| Installer | `03860e47d28249649e3615d0892fc6a0afcd555be37e04e8c3039ec67f117666` |
| Archive | `b63ed69df53de195d2b64ed46c0030628c69a2e6234bb663f05822b6a78a7406` |
| CLI | `c593b20328a09d864ab09b502bc126f3cffa2809fad27ea8bef1dd9f83246f81` |
| Original Invoice | `33ecd030df1935524add932bcf47cadd76e9df1732b0bb2d166d77cb817bda1f` |
| Edited Invoice | `20d02ec10eaece5e7f62601220f2cf2f4af30d6c0bb6bf8665a9206695005f6a` |

Follow the Invoice walkthrough in the getting started guide. Pause the first
execution at revision 2 while runnable. Change the initial total from 0 to 15
in the intake flow. Approval took 5,796 ms. Resume the first execution and
repeat with a new ID. Roll back to the original digest (5,726 ms) and repeat
once more. All three completed at revision 8. The totals were 660, 675 and
660. All three records remained after shutdown. A runnable execution is
distinct from an execution waiting on an external signal.

`cargo test --locked -p fastgentic --bin fastgentic operations::seed` passed
both tests, including an unrelated stock fixture, missing dependencies,
foreign keys, invalid row types and atomic project publication.

## Waiting work after abrupt shutdown

On the same Mac, a second private installer packaged the locally rebuilt
CLI, including its resident host, with the previously qualified external
compiler and standalone host. This does not qualify new external engine pins.

| Item | SHA-256 |
| --- | --- |
| Installer | `4ef31eff5c15eb2caba21e91ada34b35d849d95d00c6eb23dc71bd597b2b26f7` |
| Payload | `bb0921631430b5fe694d004b100839b29f9711c63afcf56d98376685ed9f50e9` |
| CLI | `34d9b6cd745d91314fc1ac6b73fe9f9c5ece9dbedb5a26286399e3667e344f1c` |
| Waiting application | `ce729f1de320c24854fd0fc14a23808ec4012f3b0f1344c3f531cd42ea3d7cb3` |
| New application | `d2a5f90a2ca79b378e58ed52f9ecd98b8cf6823147f3d786644eabba1b54c301` |

The first probe assumed one resume would finish the work. The timer advanced
to runnable at revision 5. Continuing the same execution produced "prior"
at revision 7. The replacement request returned "current". The regression
now follows bounded runnable steps and verifies the execution ID.

```sh
FASTGENTIC_TEST_INSTALLER="$INSTALLER" cargo test --locked -p fastgentic-distribution waiting_execution_survives_upgrade_and_crash -- --ignored --nocapture
```

The independent fresh project passed in 44.18 seconds with an empty PATH.
It checked the wait before the deadline, approved a JSON-only edit, forcibly
stopped its service, restarted from the retained registry and verified both
outputs. The crash occurred at a durable wait, outside a provider call.

## Local signed OCI and record recovery

The first debug packaging rehearsal exported the verified application twice.
The revised packager retains the first verified export. The first package
was tested using the steps in the first-run guide with the PC-08 adapter
`cd9d9b9a31f792af408d7121f08233c015f29b946eedb0ee26293264a5593cf4`.
The installed executable matched byte for byte. No inference was requested.
Application digest `33ecd030df1935524add932bcf47cadd76e9df1732b0bb2d166d77cb817bda1f`,
OCI manifest `9179f88bf7b394de75dd5088509dce513095e7d84f54515bcfbaeea9b1876cbc`.
The signed invoice returned 240 at revision 8 after three wakes. Reactivation
retained the record. The updated recovery CLI
`1182ebc303f0e0d69cebddff82427068c0237a486b8cb0dc3403a4cb93f68b00`
verified backup and restore digest
`878156d00ab3bd463c2cbdbe4fc3425e91992a35b7b91ace99f60fe8277a296d`.
The restored site reported ready. Read-only SQLite queries returned
`deployed|240` and `Completed|1`. Use an explicit path such as `./backup`
if the directory name is a subcommand. A bare `backup` failed argument parsing.
This was a local Mac candidate with an empty PATH, not a published installer.

The regression `cargo test --locked -p fastgentic --bin fastgentic portable_tests`
passed after correcting the temporary site's canonical path. It checks
reactivation, restored rows, incompatible schema and altered statements.

## Review corrections after 1013b57

The independent review blocked acceptance. The local project now records
first initialization and refuses a missing database. Packaging uses an
isolated state directory. The compiler output must preserve the initialized
record contract before a watched release can be signed. A site loads its
routes and probes the signed execution store before selecting a release.
A changed SQL mount is refused while nonterminal executions remain.

The debug CLI `26cd239079f0c95f3e9d366663bc27bdf725498b1cb7cded7156d1191d8e1486`
reactivated the restored site and retained 240. A fresh invoice project
ran with an empty PATH. After starting an invoice, editing
`capabilities.save.config.schema_version` to 2 produced a rejection at
revision 1. Restoring that value and changing the intake adjustment to 15
produced revision 2 in 91,899 ms. This exceeds the PC-14 target. The old
invoice finished at 660, a new one at 675 and a third after rollback at 660.
All three remained in SQLite after graceful stop.

The locked offline P3 build with nightly-2026-12-05, WASI SDK 34 and
`-Clink-self-contained=n` rebuilt the records, router, human and AI guests.
With stripped runtime descriptors and the same compiler, the resulting
registry produced these application SHA-256 values.

| Example | Digest |
| --- | --- |
| Invoice | `33ecd030df1935524add932bcf47cadd76e9df1732b0bb2d166d77cb817bda1f` |
| Worker | `c76b7b9d24738663ba11ce0a1420588e209f3db2b86aba05e154d52f871d703f` |
| Knowledge | `6341fde8c0f02dd9774bd2fc0cf69885fed612b96308357dc05447b06014b87b` |

Compilation proves no model or retrieval result. The native source builder
now stages these providers. The frozen public installer still needs its own
qualified inputs. Three loopback tests initially failed under sandbox socket
restrictions. All 45 CLI checks passed on rerun, plus nine host and 38
distribution tests. Nine opt-in checks were skipped in that run. Formatting,
strict Clippy, native boundary and security boundary checks passed.

## Integrated candidate on 10d4214

Integrated main `6178b99` locally. The two source-build changes now exercise
the added providers and the existing split JSON equivalence check. The locked
CLI suite passed 47 tests, host 10, distribution 38, with nine opt-in tests
excluded. Workspace formatting, strict Clippy for these three packages,
native boundary checks and four security boundary checks passed.

The Apple Silicon optimized build took 8m07s using two jobs.

```sh
cargo build --release --locked --offline -p fastgentic --bin fastgentic -p fastgentic-host --bin fastgentic-host -p fastgentic-compiler --bin fastgentic-compiler
RELEASE_ARCHIVE="$ARCHIVE" RELEASE_SHA256="$SHA256" cargo build --release --locked --offline -p fastgentic-release-installer
target/debug/fastgentic-distribution check-service "$INSTALLER" --watch
```

The private archive used the rebuilt native executables, the stripped P3
registry, source templates and local infrastructure and tools from the
earlier Mac rehearsal. It was installed into an empty cache with an empty PATH.

| Input | SHA-256 |
| --- | --- |
| Installer | `b9550b3ade26a53d7a3c65e25209f59d5c2b3225dfcf1e844b703f1ad9dc70bc` |
| Archive | `6f0a71802477953dc61e96d752096362634bf20a594bced039416b750be71bc9` |
| CLI | `143c15b739f9f93fd7af3a7a7d15a9133fe22a0ef2a8d874d940ba239b80f3fb` |
| Compiler | `86f9bc47d2d4f86c8769c260778f1cca51a42e3ec3cdd9382f1ad957726e18eb` |
| Host | `ac89a295a6cdc1c9e458cf127157a8e616b47ab5aef46b2d84b054539db0947e` |

The catalogue listed flow, worker, knowledge, SOR and parallel. Running
`init --example`, `validate` and `build` for workers, knowledge and invoice
reproduced all three application hashes in the previous table. The installed
Hello check passed, including source loss and rollback. One edit took 3,209 ms.
The invoice schema rejection, edit and rollback yielded 660, 675 and 660.
One compatible edit took 5,841 ms. These are individual observations.
Packaging with the previously verified adapter created no project state.
The OCI manifest was `53ffb433c6d749c039050039b3a3516fa840256b6d5b1a792b824ded1c7dca92`.
Restore verified `87f6ab39c4f822dba9214fe9cd10f0e0248b6167a43c3d79b57def1aa15a9c81`,
reported ready and returned the persisted invoice total of 240. This
exercise does not establish public installer or deployed-cloud parity.

All six [native builds](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50899169625)
passed at workflow revision `a940122` using engine source `10d4214`.
The verifier compiled with the old embedded source rejected the host change.
After rebuilding it at the qualification revision, `propose-engine-pins`
and a separate SHA-256 check of all twelve downloaded executables agreed.
All hosts changed. The compiler hashes matched on Linux and macOS and
changed on both Windows runners. The only source change in host, kernel,
compiler and dependency lock was in the host. The new inventory passed
`fastgentic-distribution check-sources`. The installer workflow now
runs the watch lifecycle in addition to its service checks.

## Installed host and provider follow-up

Review of `0a5d026` confirmed the local database fixes and the twelve engine
pins. Two remaining site findings prompted these changes. Activation now
requires a successful bounded protocol probe of the actual installed host
before the resident route and store check. Starting new work requires the
active digest. Before switching a site with unfinished work, the SQL provider
comparison includes component and release bytes as well as the declared
mounts. Both ordinary and watch-mode service checks are retained in CI.

In the private site fixture a non-host executable returned zero from
`--help` but failed the protocol probe. The active digest did not change.
The original site still reported ready at `53ffb433c6d749c039050039b3a3516fa840256b6d5b1a792b824ded1c7dca92`.
The regression also rejected an inactive digest and detected different
SQL provider bytes under identical filenames. The CLI passed 48 tests,
the host 10 and distribution 38. Nine opt-in tests were excluded. Strict
Clippy, formatting, native boundaries and four security boundary checks
passed. The hosted installer rehearsal started on the prior revision.

The [first hosted rehearsal](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50903975767)
passed all six platform jobs on `0a5d026`. Those jobs exercised watch mode.
They do not qualify the later change that checks both service paths.

## First activation and shared installer registry

The next review identified a failed first activation leaving starter data.
New record sites now probe isolated mounts first. The rejection regression
leaves no active pointer, marker or record database. A subsequent real CLI
installation of the signed invoice package activated the site with one supplier
and zero invoices. Existing databases keep their compatibility checks.

The new `fastgentic-distribution installer-catalogue` command ran with the
pinned P3 tools. It returned inventory
`905159c360fd7687ade709a999e76a2459241b37801cfd85555e2660883dd7d1`.
The local registry test rejects altered runtime bytes and extra files and
binds permissions to the inventory digest. The expanded installed service
check passed against the previous private installer with an empty PATH,
including worker and knowledge builds and a 3,177 ms Hello edit. This is
separate from the native public installer build. The CLI passed 48 checks,
the host 10 and distribution 39. Nine opt-in checks remained excluded.
Formatting, strict Clippy, actionlint and both boundary checks passed.

## Hosted installation and human-choice compatibility

All six jobs in the [both-mode rehearsal](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50907632410)
passed at `d40b547`. The [catalogue rehearsal](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50912534148)
passed at `39769f8`. The downloaded Apple Silicon archive matched GitHub's
`a8638e08ff86a7dde0c01806a159e3c829d7685e65fff3bcd9f472f1f66b88dd`.
The installer was `05f4fe33fad0c0f1bb037977d35db4e5f79a229613bd09a51123902e23c9a283`.

An isolated cache and empty PATH reproduced changed signed digests by
editing the worker instructions, knowledge top_k and invoice intake amount.
The installer still bundled a flow validator that rejected a human choice
during lowering. Using the same installer with `FASTGENTIC_REGISTRY` set
to the freshly compiled registry resolved it. Both source and native
builds now register all five runtimes, the router and the validator from
one build. The new inventory digest is
`dcb30fb76c979fbf48dd52cfe385c70bae1cc07b49304cd5110ecde078910593`.

| JSON change | Before | After |
| --- | --- | --- |
| Worker instruction | `1a765463e440cca41da79baea606eeee08162b9f1c997323c299c7e83ada0c4d` | `6b0194e35899809d9457441092e0b7b0b71de683cb6dfd50c9c42fc7370aa6d3` |
| Knowledge result count | `762d9949a8dfd7adb19797a83a289859e0471fe4856ecc42b0a14df260d31e05` | `ecb0e49786442cd389dd13aac63129ad07193958382b1c6e87edca99d772a89f` |
| Invoice intake | `bea2a7214bee39921ee94dc62382a0cd3ca4bce5a361f1d4526c943bc0c65128` | `0d192a23c14965b2ee415841524eb89765eabb1b828f835f1d650e76809c82a8` |

The new registry compiled a human choice with a 300,000 ms deadline
(`de5cbe4f568bbcadb02ccbae1eec11f415bc4a034603e67995eabed7e0c43999`),
then 600,000 ms (`19505a2bc3000692709c69bfe6a86262e32d9b5f81dbccf398683ecd093f15f7`).
A title-only edit produced
`cf472777b73be565abef7cb148126f2f12568161663fc60bc2a25401112cdadf`.
Changing the subscription and matching event action produced
`3b55f97c559359c39cf081dc0b6f6b6849e5b7d0c4182f90636b6cb7fee8d2cf`.
One watched service advanced from the first to the last. The two signed
invocations each waited at revision 4 on their respective subscriptions,
`review` and `revised`. The test did not render UI or deliver a decision.
It verifies signed definitions and runtime waits only. The separate
timer recovery test covers resuming old work. The local suite again passed
97 tests with nine opt-in exclusions. The six-target installer checks now
also compile a human choice before accepting a watch-mode candidate.

## Six-target human-choice installer rehearsal

[Run 50917985774](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50917985774)
succeeded in 28m13s on `42b56475fc30568001ccb0e873643d71745f1a96acbd9a04617e5685685a7361`.
Verified with `gh run view 50917985774 --json headSha,jobs`. The catalogue,
Linux ingress, both Windows grants jobs and six native builds passed
(x86_64 and Arm64 on Linux, Windows and macOS). The build matrix runs
signed travel and exercises the installed authenticated service with
`check-service` both with and without `--watch`. This qualifies that
candidate only. It does not establish cloud rollout, production secret
rotation, Rig inclusion or independent acceptance.

GitHub archive SHA-256 values from
`gh api repos/profitgrowinginnovator/fastgentic/actions/runs/50917985774/artifacts`.
These are service-reported ZIP digests. The Apple Silicon installer digest appears separately below.

| Archive | SHA-256 |
| --- | --- |
| `binary-aarch64-apple-darwin` | `a1b0cdb7c6f0682ada1ceb6ffb4b0d573fe3214fabf133699ced25135824d16a` |
| `binary-aarch64-pc-windows-msvc` | `a1fb9f7650ec1b2f5a08783a6e954811c3b8d97f3453cd779f003b9ff42b1b03` |
| `binary-aarch64-unknown-linux-gnu` | `8f8e69f7d758f3ddcecbfcb612c96ecbf14f9d49495e423a11e3a4dabfd5b43a` |
| `binary-x86_64-apple-darwin` | `8be84f94519d378c4030d4caab86952e965c95b061a0db2216c14d1f30d643d4` |
| `binary-x86_64-pc-windows-msvc` | `42e68848ffd3aab0917a97aa405a0c84e7ecf52bcfdfe2cf7192b6f679a34428` |
| `binary-x86_64-unknown-linux-gnu` | `d67ce415899783d9eb628748a83d8a5287e77e82a484a98d0a44c4e43cd22c46` |
| `cloud-ingress-amd64` | `257d77be38c2526b4ddcbc6df4cd7ece9ee5ee6376793fe065a71b76aef75c51` |
| `engines-aarch64-apple-darwin` | `a7e9fd1394547bc5c57f204161e52f21f4613ef64015c5514605770527fb3348` |
| `engines-aarch64-pc-windows-msvc` | `a36e827a3a1db308cc6c48057d0a5a4964a730399c0e9e478ba298b290c5847d` |
| `engines-aarch64-unknown-linux-gnu` | `76dbf24d15a240f27881a23e7110e00dfb42a6ed6cb88b7465cae3fdf086edaa` |
| `engines-x86_64-apple-darwin` | `abb1810699403ffab0e96062677023d01ffdfa0238920b8d15bde41db6fbc6e7` |
| `engines-x86_64-pc-windows-msvc` | `4f33700b0b9985b21c987c01d12736e1827eef3dbfd0af609ada4113b5766e4e` |
| `engines-x86_64-unknown-linux-gnu` | `f24f62c4f1d55669d9536c7e498f9184ad5ed2c7ce2ccb01685962c802e18519` |
| `installer-catalogue` | `9d967f3cd0d99b28d9037f17fdc531621683123b2c35d79ae7f0394e88ce87d7` |

## Local reader rotation and installed recovery

On 22 December 2026, Apple Silicon, Cargo 1.97.0, source `42b5647`
with the local values regression extended. The same development reader
now resolves the original value before two CLI processes race to update
it. It then observes the winner, removal and restoration without reopening.
Production workload and Vault rotation remain open.

```sh
cargo fmt --all -- --check
cargo clippy --locked -p fastgentic --bin fastgentic --test local_values_cli -- -D warnings
cargo test --locked -p fastgentic --test local_values_cli --test local_configuration_cli --test catalogue_cli --bin fastgentic
cargo test --locked -p fastgentic-policy -p fastgentic-ingress --tests -p fastgentic-distribution
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
gh run download 50917985774 --name binary-aarch64-apple-darwin --dir target/pc13-hosted
shasum -a 256 target/pc13-hosted/fastgentic-aarch64-apple-darwin
target/debug/deps/fastgentic_ingress-fb3308943c2f15d1 platform_metrics_http --ignored
FASTGENTIC_TEST_INSTALLER=target/pc13-hosted/fastgentic-aarch64-apple-darwin target/debug/deps/fastgentic_distribution-103f7ceddffe5004 waiting_execution_survives_upgrade_and_crash --ignored
```

Formatting, strict Clippy, native and WIT boundaries and four security
tests passed. The native check needed network access for the pinned
nightly. Three CLI tests initially failed with sandbox permission errors.
With loopback access all 48 CLI tests passed. Distribution passed 39,
ingress four and policy seven, with 14 opt-in cases initially excluded.
The separately invoked ingress HTTP metrics test passed in 0.26 s.
Test executable suffixes vary by build. Use the paths printed by Cargo.

The extracted Apple Silicon installer SHA-256 was
`c1809651d97ded4e175f753cfca59a5579ad93ae2573247db26ac32de2e63dbd`.
The separate empty-PATH timer recovery test passed in 51.95 s.
Watch activated revision 2 in 3,902 ms. After forced termination, the
replacement loaded revision 2, the waiting execution completed with
`prior` and a new execution completed with `current`. Twelve opt-in
cases remain excluded across these suites, including prepared demo,
signing, model, resident gateway and historical policy fixtures.

## Installed Rig and operator policy qualification, 22 December 2026

Base `42b56475fc30568001ccb0e873643d71745f1a96acbd9a04617e5685685a7361`.
The hosted Apple Silicon installer from the six-target run above supplied the
CLI, host and compiler. Local tests used the changes committed in
`ab6b38e`, `cd15a7f`, `ff790e4` and `006cfbc` on `pc/13-lifecycle`.
No application ABI, shared Cargo lock, host, compiler or frontend change.
No production authority or cloud resources were used.

### Installed adapter and secret changes

The installed CLI built a new invoice project with empty PATH and private
cache, signed the OCI layout with its development key, installed it and
reported ready after activation. The installed 60,411,000-byte Arm64
executable matched the Rig 0.47.2 build byte for byte. The invoice used
the record provider. The signed model tests launched the installed adapter
separately with scoped grants and private test configuration.

| Item | SHA-256 |
| --- | --- |
| Invoice | `13cecac48f39ce1b55ff88faf27800122923ae01be66ca70330bcbc6ff03d887` |
| Signed OCI manifest | `2774a16f5d4d6af585773a2598f59380f31413d0434975d3826914652f2926a5` |
| Installed Rig | `bfbe6384dd624aa35a842e350f6a5aa2acf7e864a16b1fdbe51e16df701f39ae` |
| Signed test worker component | `170f4e7c3096c12595b9d43db1208473f49ea41fd47728c295a978c11d6f6ad0` |
| Model adapter carrier | `99ebf7e04b56666195a3f36e746ec55d629a2c7c1f40750f6d059b31701fe336` |
| SQLite | `e8529537692e95650f58a8f238a45314c6f72b83522f870a196dcf178a38a66a` |

Two signed worker tests passed in 232.41 s. The loopback provider saw
one original bearer, no call after removal and a different bearer after
replacement. The separate configuration test switched the running adapter
to a registered second endpoint without forwarding the bearer. Removing
the configuration stopped dispatch. The local model responses were synthetic.
These checks cover local development values, not production model inference
or automatic supervisor configuration.

From the repository root with the downloaded installer in
`target/pc13-hosted`, an unused `target/pc13-site` path and the qualified P3
tools under `/private/tmp/fastgentic-p3-qualification`, run the following
in zsh. The signed Vault test uses only the isolated identity and envelope builds.

```sh
cargo +nightly-2026-12-05 build -j 3 --locked --manifest-path spikes/rig-workers/Cargo.toml --features http-tls --bin rig-adapter
CARGO_TARGET_DIR="$PWD/target/pc13-guests" python3 scripts/cargo-v4.py build --locked --release -j 3 --target wasm32-wasip3 -p fastgentic-model-adapter-provider -p fastgentic-kernel-fixture -p fastgentic-sqlite-provider -p fastgentic-envelope-key-provider -p fastgentic-identity-provider --bins --features fastgentic-sqlite-provider/execution-history
(
base="$PWD/target/pc13-site"
asset="$PWD/target/pc13-hosted/fastgentic-aarch64-apple-darwin"
candidate() { PATH="$base/empty" XDG_CACHE_HOME="$base/cache" LOCALAPPDATA="$base/appdata" "$asset" "$@"; }
mkdir -m 700 "$base"
mkdir "$base/empty"
adapter="$PWD/spikes/rig-workers/target/debug/rig-adapter"
cd "$base"
candidate init billing --example invoice
cd billing
candidate build application.json -o application.wasm
candidate package application.wasm --target oci --rig-adapter "$adapter"
mkdir -m 700 ../site
candidate install release.oci ../site/releases --trust .fastgentic/development.pub.pem
installed=(../site/releases/*/rig-adapter)
cmp "$adapter" "$installed"
candidate site ../site activate "$(basename "$(dirname "$installed")")"
candidate site ../site status
)
export FASTGENTIC_MODEL_GUESTS="$PWD/target/pc13-guests/wasm32-wasip3/release"
export FASTGENTIC_CONFIG_STORE_WASM="$FASTGENTIC_MODEL_GUESTS/sqlite-provider.wasm"
export FASTGENTIC_SQL_STORE_WASM="$FASTGENTIC_CONFIG_STORE_WASM"
export FASTGENTIC_TEST_CLI="$PWD/target/pc13-hosted/fastgentic-aarch64-apple-darwin"
adapter=("$PWD"/target/pc13-site/site/releases/*/rig-adapter)
export FASTGENTIC_RIG_ADAPTER="$adapter"
export RAYON_NUM_THREADS=3
cargo test -j 3 --locked -p fastgentic-provider-contracts --test signed_model -- signed_worker_uses_authenticated_native_rig_without_model_credentials signed_worker_uses_cli_managed_profile_and_separate_secret_reference --ignored --test-threads=1
```

### Signed provider builds and rotation

Vault 1.20.2 ran with disposable TLS storage and test identities. Two Vault
tests passed in 26.01 s, covering transit key rotation, rewrap, revocation,
expiry and workload reauthentication. Initial identity packaging failed
because its generated manifest still required base64 0.22.1 and its lock
pinned 0.23.1. The envelope build then failed because the isolated provider
contracts omitted sha2 0.11.3. Both isolated builds now succeed with
`--offline --locked`. The envelope lock adds the same eight packages and
versions used in the workspace graph. Both components passed wasm-tools
1.264.0 validation with 19 P3 imports each, including P3 random.

| Component | SHA-256 |
| --- | --- |
| Identity | `b82cfcdcfc0296eb2abe7f6020f803c5a16f481208999ba9992cb8088c6ddecc` |
| Envelope key | `b6096554d748d4e2e802d809907d26bdb57fe4b624d35a889e3373d4f77d27ce` |

```sh
cargo test -j 3 --locked -p fastgentic-value-secrets --features signed-key-route --test vault -- real_vault_envelope_tamper_rewrap_retention_and_revocation workload_assertions_bootstrap_expire_reauthenticate_and_revoke --ignored --test-threads=1
cargo build --locked -p fastgentic-distribution
export CARGO_BUILD_JOBS=3
archive=(~/.cargo/registry/cache/*/getrandom-0.2.17.crate)
target/debug/fastgentic-distribution build-identity "$archive" target/pc13-identity2
target/debug/fastgentic-distribution build-envelope-key "$archive" target/pc13-envelope2
export FASTGENTIC_IDENTITY_WASM="$PWD/target/pc13-identity2/target/wasm32-wasip3/release/fastgentic-identity-provider.wasm"
export FASTGENTIC_ENVELOPE_KEY_WASM="$PWD/target/pc13-envelope2/target/wasm32-wasip3/release/fastgentic-envelope-key-provider.wasm"
cargo test -j 3 --locked --offline -p fastgentic-value-secrets --features signed-key-route --test vault signed_sqlite_identity_and_workload_credentials_use_signed_key_unwrap -- --ignored
```

### Installer edits and shared checks

Implementation through `9b810c04a1eab715d94b180e08f351211782a972a5b51a46171704ea23a909a2`.
The extended installer check passed locally against the hosted Apple Silicon
binary. Each JSON edit changed the component. Restoring the original definition
reproduced the original digest. The Hello service accepted a live edit in
4,715 ms, retained the healthy release after invalid source, rolled back at
revision 3 and stopped cleanly. Worker and knowledge rows measure builds only.

| JSON change | Original SHA-256 | Edited SHA-256 |
| --- | --- | --- |
| Worker max_output_tokens 256 to 192 | `1a765463e440cca41da79baea606eeee08162b9f1c997323c299c7e83ada0c4d` | `c77fa4a9a012d8001678f1e7418140465bc5edd1fae3759cd29f88e44d395676` |
| Knowledge top_k 2 to 1 | `762d9949a8dfd7adb19797a83a289859e0471fe4856ecc42b0a14df260d31e05` | `ecb0e49786442cd389dd13aac63129ad07193958382b1c6e87edca99d772a89f` |

Ingress started a governed resident host from two inventoried synthetic images
with a separate operator directory. It refused startup before selection,
refused the second image before promotion and refused the old image after
promotion. The selected image restarted twice. This exercises startup without
application routes. It does not drain running replicas or verify a cloud mount.

```sh
target/debug/fastgentic-distribution check-service target/pc13-hosted/fastgentic-aarch64-apple-darwin --watch
set -e
export CARGO_BUILD_JOBS=3
cargo fmt --all -- --check
cargo clippy --locked -p fastgentic-ingress -p fastgentic-distribution -p fastgentic-provider-contracts --all-targets -- -D warnings
cargo test --locked -p fastgentic-ingress -p fastgentic-distribution -p fastgentic-policy -p fastgentic-provider-contracts --tests
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
target/debug/fastgentic-distribution check-sources
cargo test --locked --manifest-path scripts/inventory/Cargo.toml --test isolated
cargo test --locked -p fastgentic-distribution real_signatures_reject_tampering_and_the_wrong_identity -- --ignored
set -e
cargo audit --file Cargo.lock
for lock in scripts/pr10/{identity,envelope-key}.lock spikes/rig-workers/Cargo.lock; do cargo audit --no-fetch --file "$lock"; done
(cd sdk && npm ci --ignore-scripts --no-audit --no-fund && npm test && node tests/build-examples.mjs)
(cd sdk && python3 tests/pack.py && node tests/bundle-native.cjs)
```

The four Rust suites passed 82 tests, 23 opt-in exclusions before separate
runs. The real minisign test passed with throwaway keys. The two isolated
dependency tests and four security checks passed. Formatting, Clippy,
native boundaries, WIT consistency and source pins passed. RustSec loaded
1,673 advisories and returned success with 4, 3, 3 and 6 allowed warnings
respectively. SQLite's vendored C code emitted 33 build warnings. The SDK
first failed nine tests on Node 20.11.0. On the CI major, Node 24.18.0,
all 74 passed. After redirecting the sandbox-blocked npm cache to a temporary
directory the three clean package consumers and iOS and Android bundles passed.

The combined signed SQLite, identity, workload and envelope-key test passed
in 159.99 s with a real disposable Vault. This covers the encrypted provider
path separately from the development adapter test.

### Remaining acceptance gates

- The deployment operator needs to exercise the chosen private cloud profile
  with its external store, workload identity, operator-owned selection and
  rollback. This checkout has no provisioned enterprise Lima fixture or
  approved cloud target. Do not reuse unrelated credentials or resources.
- The release operator needs six-platform results on the final installer
  revision. The Rig exercise covers an optional Unix OCI layer on Apple
  Silicon. It does not establish bundled Rig on every platform.
- The independent reviewer must review ADR 0060, final code and exact-head
  evidence. No dependent brief is unlocked. Preserve the travel and buyer
  funding prepared profiles pending their separately owned parity tests.
- To back out, keep the prior installer and retained signed releases. Revert
  a policy change using a newly signed higher revision, never by erasing the
  external selection. No persistent data or production secrets changed.

### 0.5.1 qualification decision and Cloud Run dry run

On 22 December the owner approved version 0.5.1 for PC-13 qualification
only. [Run 51008519760](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51008519760)
correctly refused to reuse published 0.5.0 for changed inputs. The project
and lock now name 0.5.1. The supported series still begins at 0.5.0.
No merge, publication, traffic change or deployment was approved.

The hosted Apple Silicon candidate at `42b5647` packaged the portable
signed fixture from [main run 50895475502](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50895475502).
The main production-fixture job passed. Using the empty-PATH candidate
function above, in the same shell as the fresh installation, run

```sh
gh run download 50895475502 --name signed-packaging-fixture --dir "$base/cloud-project"
cd "$base/cloud-project"
candidate package application.wasm --target cloud-run -o image
candidate deploy application.wasm --target gcp --dry-run > ../offline-plan.json
```

Both commands succeeded. The generated context uses a digest-pinned
distroless Debian 13 base and UID/GID 65532. The application SHA-256 was
`0462582e99fcaf31cf26cde9977cf0634f71c911a2557374505813e61df7a6af`.
The plan and context agreed on release
`5412ff083a8ddafbf719bc58de9f7b7a3cedd4a93a8045f8023b645e67215210`.
This was an offline compatibility check with synthetic deployment settings.

### Native engine inventory for 0.5.1

[Run 51008971195](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51008971195)
on `6edae1bbfb74d7b3c174db7578539801ba7f0ed821569f4aefe00ec08064a329`
built the frozen source
`2a63c4e106441207da30712c2b71efa51dcd92b91076875c83267510bfca9db3`.
Only the engine source file and two literal workflow references changed
between those revisions. The first two Apple Silicon jobs timed out before
runner assignment. GitHub reported hosted capacity constraints. Attempt
three ran that job on a native runner and all six jobs finished successfully.
The five successful pairs stayed in the same run.

```sh
gh run view 51008971195 --json status,conclusion,headSha,attempt,jobs
gh run download 51008971195 --pattern 'native-engines-*' --dir target/pc13-051-engines
target/debug/fastgentic-distribution propose-engine-pins 51008971195 target/pc13-051-engines > target/pc13-051-pins.json
file target/pc13-051-engines/*/*
shasum -a 256 target/pc13-051-engines/*/* target/pc13-051-pins.json
cmp target/pc13-051-pins.json scripts/binstall/engine-pins.json
target/debug/fastgentic-distribution check-sources
target/debug/fastgentic-distribution engine-run
```

All twelve regular files had the expected architecture and platform format.
Each SHA-256 matched the proposed [inventory](../../scripts/binstall/engine-pins.json),
whose SHA-256 was `5bde83471d3e04fab11bf4f72858f63ce315dc420ecb86c3baaf7a8aaa544f9e`.
Compared with run 50899169625, both Windows pairs changed. The macOS
and Linux pairs reproduced all eight prior hashes. Source validation passed
and the distribution tool selected run 51008971195. Installer qualification
and independent review are separate from this native build.

### Independent lifecycle review and corrections

The independent reviewer blocked revision
`b90be97faf0603e0cd24c93ed0ed2d2675e3da3db362c954806b0232a13485d7`.
They reproduced the engine inventory, checked ADR 0060 and passed 7 policy
tests, 8 lifecycle cases and an ingress startup case with two opt-in policy
fixtures skipped. [Installer rehearsal 51019127949](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51019127949)
uses that earlier revision and cannot qualify the following changes.

* Rejected watch edits could leave unapproved objects. The writer lock now
  covers object staging through approval. A cancelled or failed writer
  discards its new files and never claims an existing directory. The
  directory bound also covers leftovers after abrupt process death.
* Site activation could remove a pending route. Wake previously restored
  just the entry route, so a sibling dispatch could resolve the new
  release. Activation now checks all pending application routes in the
  candidate, including their signed envelopes in host preflight. Wake
  supplies the pinned routes together. Infrastructure stays current.

The CLI suite passed 50 cases including repeated rejected writes, staging
guard disposal, preserving prior objects, the object limit and rejecting
entry or sibling removal before the pointer changes. Strict Clippy passed.
The earlier distribution suite passed 39 with 9 opt-in exclusions.
The signed site fixture uses the catalogue-approved internal `validate`
capability. Its first draft used an unregistered permission and the compiler
correctly refused it. Use an absolute asset path because Cargo changes into
the crate directory. Debug packaging exceeded the unchanged 300 s command
limit. Verify the optimized candidate separately.

```sh
cargo test --locked --offline -p fastgentic --bin fastgentic --test catalogue_cli --test local_configuration_cli --test local_values_cli
cargo clippy --locked --offline -p fastgentic --bin fastgentic -p fastgentic-distribution --all-targets -- -D warnings
FASTGENTIC_TEST_INSTALLER="$asset" cargo test --locked --offline -p fastgentic-distribution installed_site_timer_pins_sibling -- --ignored --nocapture
```

Review and final installer evidence still need the corrected revision.
The operator-owned cloud qualification remains open.

## Local and installer acceptance

On 22 December 2026 the owner transferred the live operator exercise to
[PC-20](../../prs/PRs/PC-20-cutover.md#mandatory-private-deployment-exercise).
It remains mandatory before production. The local and installer lifecycle
was independently reviewed at `b83f0707e7d5859c1a28100c342c883b119d8bc58b59674014ea60661178de2a`.
The read-only reviewer rechecked the [final qualification record](pc13/installer-qualification.md)
including the six installer builds, engine receipts, signed recovery tests,
and matching local and hosted packaging. The GitHub revision association
and five unavailable installer archive hashes rely on the recorded run.
The hosted installer exercised recovery with in-flight work after upgrade,
forced termination and rollback. This satisfies the revised engineering
dependency for PC-14. The accepted artifact is the 0.5.1 candidate. No
publication, deployment or merge is implied.

The operator exercise has never run. Local policy selection tests establish
startup enforcement only. Browser-driven decisions and live inference across
all edits remain part of integrated application and cutover verification.
Historical pending statements above describe the state before this decision.
