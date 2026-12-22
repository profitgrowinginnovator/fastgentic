> Historical qualification record. The later [scope and acceptance decision](../PR-PC-13.md#local-and-installer-acceptance) supersedes the pending status below.

# PC-13 qualification record · 22 December 2026

[Draft PR 87](https://github.com/profitgrowinginnovator/fastgentic/pull/87)
at [b83f0707e7d5859c1a28100c342c883b119d8bc58b59674014ea60661178de2a](https://github.com/profitgrowinginnovator/fastgentic/commit/b83f0707e7d5859c1a28100c342c883b119d8bc58b59674014ea60661178de2a)
is the review target. This separate record preserves the reviewed Git revision.
See the [source evidence and exact earlier commands](https://github.com/profitgrowinginnovator/fastgentic/blob/b83f0707e7d5859c1a28100c342c883b119d8bc58b59674014ea60661178de2a/docs/evidence/PR-PC-13.md).

**Acceptance remains open.** The owner instructed us to keep live qualification
blocked and finish local and GitHub checks. There is no authorized private
installation with its external store, workload identity and operator-controlled
selection. The deployment operator must demonstrate policy rollout, revocation,
recovery and rollback on that profile. No environment was provisioned. No
publication, merge or live deployment was performed. No dependency was unlocked.

## Independent review

The separate reviewer compared PC-13 with `6178b99`, verified ADR 0060
within the operator-owned startup boundary, and reproduced the 12 native
hashes and file architectures. The first review blocked `b90be97` because
rejected watch versions could accumulate on disk and unfinished executions
could lose their entry or sibling routes. The reviewer passed the code at
`b83f070` after repeating 10 targeted CLI tests, checking the inventory and
confirming both corrections. Code review and milestone acceptance are separate.

1. Compatible behaviour changes work in JSON. The signed presentation tests
   cover definitions and waits. Full browser rendering and decision delivery
   remain outside those results.
2. The CLI and registry work across applications. Record seeding is still
   limited to the supported schema and named SQL statements.
3. Unchanged frontend and gateway discovery across the full edit set needs
   a separate end-to-end demonstration.
4. One installed CLI handles the local lifecycle. Rejected watch objects are
   bounded and active work keeps the original application across activation.
   A hard stop may leave an incomplete object directory.
5. Signature, rotation, crash and recovery evidence is recorded below. Live
   replica revocation and private deployment evidence remain outstanding.
6. The shared source catalogue replaces the old tool seed registry. Prepared
   travel and buyer-funding profiles await their own parity and retirement work.

## Exact local checks

Mac arm64, Apple M3, 16 GiB. Rust and Cargo 1.97.0, Node 24.18.0. The
optimized CLI SHA-256 was `14b6f4e49990520ebda5277caef3bf8f97fe8631c81b0cae24cd757476d796c2`.
The compiler and host matched the Apple Silicon pair in the
[engine inventory](https://github.com/profitgrowinginnovator/fastgentic/blob/b83f0707e7d5859c1a28100c342c883b119d8bc58b59674014ea60661178de2a/scripts/binstall/engine-pins.json).
[All six native jobs](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51008971195)
passed on attempt three after two hosted Apple Silicon capacity failures.
The engine source is `2a63c4e106441207da30712c2b71efa51dcd92b91076875c83267510bfca9db3`.
The inventory SHA-256 is `5bde83471d3e04fab11bf4f72858f63ce315dc420ecb86c3baaf7a8aaa544f9e`.

The earlier installer from [run 50917985774](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50917985774)
failed the signed sibling test in 179.95 s. The old timer returned
`current` instead of `prior`. Debug packaging exceeded the unchanged
300 s command limit. The locally staged optimized candidate passed both
signed tests in 279.61 s. Activation and rollback each preserved the
expected sibling response. A forced stop and restart resumed the old
execution and ran new work on the current release.

The following checks returned zero. CLI 50 passed. Distribution, policy,
ingress and provider contracts passed 82 with 24 opt-in exclusions before
separate runs. Two inventory checks, both disposable signing cases, HTTP
metrics and four security cases passed. Formatting, strict Clippy, WIT,
native boundaries, source pins and constitution checks passed. The offline
RustSec audit returned 4, 3, 3 and 6 allowed warnings on the workspace,
identity, envelope and Rig locks. All 74 SDK cases, three clean consumers
and both mobile bundles passed. Metro warned about terminal color settings.

```sh
cargo test --locked --offline -p fastgentic --bin fastgentic --test catalogue_cli --test local_configuration_cli --test local_values_cli && cargo clippy --locked --offline -p fastgentic --bin fastgentic -p fastgentic-distribution --all-targets -- -D warnings
cargo fmt --all -- --check
git diff --check 6178b99 HEAD
cargo run --locked --offline -p fastgentic-distribution -- check-sources
target/debug/fastgentic-distribution engine-run
cargo test --locked --offline -p fastgentic-distribution -p fastgentic-policy -p fastgentic-ingress -p fastgentic-provider-contracts --tests
cargo test --locked --offline --manifest-path scripts/inventory/Cargo.toml --test isolated
cargo test --locked --offline -p fastgentic-distribution real_signatures_reject_tampering_and_the_wrong_identity -- --ignored
cargo test --locked --offline -p fastgentic-distribution actual_signed_snapshot_preserves_legacy_metadata_and_raw_signature_contract -- --ignored
cargo test --locked --offline -p fastgentic-ingress platform_metrics_http -- --ignored
python3 scripts/check-native-boundary.py
python3 scripts/pr13/test_security_boundaries.py
node scripts/orchestration/check-constitution.mjs
for lock in Cargo.lock scripts/pr10/identity.lock scripts/pr10/envelope-key.lock spikes/rig-workers/Cargo.lock; do cargo audit --no-fetch --file "$lock"; done
(cd sdk && npm ci --ignore-scripts --no-audit --no-fund && npm test && node tests/build-examples.mjs && python3 tests/pack.py && node tests/bundle-native.cjs)
cargo build --locked --offline --release -j 2 -p fastgentic --bin fastgentic
FASTGENTIC_TEST_INSTALLER="$PWD/target/pc13-release051/bin/fastgentic" cargo test --locked --offline -p fastgentic-distribution service_check::lifecycle -- --ignored --nocapture --test-threads=1
```

The disposable TLS Vault run passed the two rotation and revocation tests
in 9.11 s and the signed SQLite, identity and workload unwrap test in
160.41 s. These used the isolated signed provider artifacts and commands
in the source evidence. No production identities were used.


The empty-PATH service checks passed with and without watch. Both reported
the signed application digest `f545f319457e841d226fd3dde5499be0a53e321a24d8e5b8ea3e22236a1bcdeb`.
Watch approved revision 2 in 6,272 ms, rejected malformed input, rolled
back at revision 3 and stopped. The newly signed invoice OCI manifest
was `ea9233c29455f00bc24c2b9075952dacfa2d9382af2c9f7e464ec0fe4c48bd81`.
The installed Rig 0.47.2 executable matched the expected hash
`bfbe6384dd624aa35a842e350f6a5aa2acf7e864a16b1fdbe51e16df701f39ae`.
The two signed worker rotation tests passed in 154.24 s with a synthetic
HTTP provider. They do not establish live model inference. The test
commands follow the source evidence with `target/pc13-051site` as the
new temporary site and `target/pc13-release051/bin/fastgentic` as the CLI.

```sh
set -e
target/debug/fastgentic-distribution check-service target/pc13-release051/bin/fastgentic
target/debug/fastgentic-distribution check-service target/pc13-release051/bin/fastgentic --watch
```

The standard local suite did not run the optional prepared Travel, House
Buying, historical policy, private model or browser fixtures. These require
their own provisioned inputs. The signed recovery, signing, HTTP metrics
and two installed worker cases above ran explicitly. The receipt and
deployment gates for a production release are independent of these checks.

## Parallel PC-14 work

[PC-14 benchmark evidence](https://github.com/profitgrowinginnovator/fastgentic/blob/3de24f8/docs/evidence/PR-PC-14.md)
records the signed fixture, raw samples, unsuccessful runs and remaining
gates. Both recovery tests passed with the PC-13 lifecycle fixes and the
PC-14 shared code cache in 304.01 s. The five fresh projects all passed.
The 30 cached JSON edits reached a verified response in 4.683 s at p95.
The 30 warm CLI calls took 128.6 ms at p95, above the 100 ms target.
The five first edits to new digests took 11.47 s at p95. The measurements
are local CLI observations and do not qualify browser startup, the
container, or full mixed-tenant load. No PC-14 distribution was assembled
from the PC-13 engine pins. Requalify and rerun on the accepted PC-13 base.

## Hosted checks and local cloud packaging

At the reviewed revision the [PR checks](https://github.com/profitgrowinginnovator/fastgentic/pull/87/checks)
showed 17 successes and 16 skips. The Model SDK Apple Silicon job passed
on the targeted rerun. Skips do not establish qualification. The separate
[0.5.1 installer rehearsal](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723)
used a development branch dispatch without publication. The catalogue
missed a hosted Apple Silicon assignment and passed on the next attempt.
The Intel Mac and both Linux and both Windows installers passed. The
Apple Silicon installer initially expired unassigned after 15m02s and
passed on [attempt 5](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723/attempts/5).

GitHub reported these SHA-256 values for the artifact archives. They
identify ZIPs and differ from the checksums of extracted executables.

| Artifact | Archive SHA-256 |
|---|---|
| binary-aarch64-apple-darwin | `2cb88e7e2c65816c343814777eb592aecc93259119a450991be742ee5613aa96` |
| binary-x86_64-apple-darwin | `9e3993f8ec3cb68e3de067e5618964dc137c632c95931f509dbc613b6cbbbb91` |
| binary-x86_64-unknown-linux-gnu | `a58dfd6d86d5e593d5509623709ee769a3c637980a033db741cb3ed909784fee` |
| binary-aarch64-unknown-linux-gnu | `9f72667b37950b33843d5823ca321b9ffb811f39838843ba8114efd8f97d5800` |
| binary-x86_64-pc-windows-msvc | `19817a3cd917348a8f250b6fae50bcc15e6ee6d5987bd5459f62680fc1f2a648` |
| binary-aarch64-pc-windows-msvc | `8d6f992090127492a1acefbe479b826a58dbb13b6088a000611cea7afaeba533` |
| cloud-ingress-amd64 | `c75f92cd14d58dd1380bf04247c7903d728f7ae50ebb0622b0fe1a6ea84cb15b` |

For local packaging only, a disposable copy of the optimized CLI layout
included the reviewed Linux host from the qualified engine inventory and
the Linux ingress from this installer run. Both were checked as x86-64
ELF files. Local cloud tool checksums were recorded using the layout in
`crates/distribution/src/build.rs`. This is a locally assembled fixture.
The signed application came from the signed-packaging-fixture artifact
of [50895475502](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50895475502).
The candidate used an empty PATH and fresh local caches.

```sh
candidate package application.wasm --target cloud-run -o image
candidate deploy application.wasm --target gcp --dry-run > ../offline-plan.json
```

Both commands passed and the plan selected zero initial traffic.
Extracted host and ingress bytes matched the package image. The plan and
packaging result agreed on the same release.

| Local input or result | SHA-256 |
|---|---|
| Linux host | `342abf8a9be73040699aa491748b394e941e8e2f957c84b8c094734828339213` |
| Linux ingress | `c5def3300ff3e02f3a19fe8f78368d74f27b391c1dd378bff931fd6e4b643e7a` |
| Application | `0462582e99fcaf31cf26cde9977cf0634f71c911a2557374505813e61df7a6af` |
| Release | `e3de377cb58efd90f78f84a625157abd4f60f15122405016da4c9692987a21fc` |
| Image ingress manifest | `41e6e691a61661a122d8edb51a17e913924a95ee93f9e28e2b4b54d2a1a161a4` |
| Offline plan | `a924e3330dbeb10d290d120f4e15743bca45a495be5283bb8e9e63ead5b4c128` |

## Final installer disposition

**All six installer jobs passed.** The original Apple Silicon [job](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723/job/157535015161)
waited 902 seconds without acquiring a runner. Two more requests
([first](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723/job/157549003479)
and [second](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723/job/157560133683))
each waited 900 seconds. Attempt 4 finished at 10:35:21 UTC without
assignment. On the owner's renewed request, retrying only the failed
job preserved the other five successful builds and the reviewed head.
The [native Apple Silicon job](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51021574723/job/157605877773)
ran 11:29:04–11:46:14 UTC, 1,030 seconds. The complete workflow succeeded
on attempt 5. The improvements here came from selective retry within the
existing workflow. The shadow planner and isolated cache experiment were
separate drafts. No new skip logic or runner substitution was used.

All 12 retained input and platform artifacts kept the earlier IDs and
archive digests. GitHub added two Apple artifacts. All 14 belong to the
reviewed head. Downloaded all six engine receipt archives plus installer
archive 17543097375 through GitHub's artifact API. Checked the archive
SHA-256 against GitHub before extracting. The six receipts matched the
source commit, workflow 51008971195, platform compiler and host pairs,
Linux cloud host and applicable Windows overlay in the pinned inventory.
The extracted Apple Silicon installer SHA-256 is
`2b9f5257d9ecb80bc79f043c9e590a9e24aaa9536c28b7eb577775b70e4da101`.

The downloaded installer repeated the offline Cloud Run package and GCP
dry-run commands above with a new empty PATH directory and new caches.
The plan selected zero initial traffic. Linux host, ingress, application,
release, ingress manifest and plan matched all six table values exactly.

```sh
gh run rerun 51021574723 --job 157560133683
gh run view 51021574723 --json event,headBranch,headSha,status,conclusion,attempt,jobs
FASTGENTIC_TEST_INSTALLER="$PWD/target/pc13-hosted051/fastgentic-aarch64-apple-darwin" cargo test --locked --offline -p fastgentic-distribution service_check::lifecycle -- --ignored --nocapture --test-threads=1
```

The GitHub installer passed both signed lifecycle checks in 328.74 s
on this Mac. Timer resumption retained the pinned sibling after activation
and rollback. A waiting execution survived an upgrade, forced stop and
restart. New work ran on the current release. The test filter selected
two lifecycle tests, with 45 other unit cases filtered and no failures.

Live operator qualification remains blocked at the owner's direction.

## Independent evidence review

The separate read-only reviewer rechecked b83f070 after the final qualification.
Code review, local checks and hosted evidence passed. The reviewer confirmed
six successful builds in the saved log, all six engine archives, the Windows
overlays, the Apple Silicon installer archive and executable, both lifecycle
tests and matching local and hosted packaging with zero initial traffic.
The reviewer relied on this run record for the GitHub revision association
and for the other five installer archive hashes. No further local or GitHub
repair was identified. The owner-directed live gate above remains open.
