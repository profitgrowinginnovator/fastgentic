# RD-4 resident gateway qualification

## Historical development slices

This is the bounded first development slice for [PR-RD-4](../../prs/done/PR-RD-4.md),
brief revision present in the checkout at `096b7efb36ee5dbe6512977a22f5bb0772497fb7ee2f06b2a5523c67063ee88b`.
The exact base is `5cb8c0ff2491712706600bb32a7d94eff1163e71c063de9a54c550bc7031c06c`.
The `symphony/RD-4` handoff was preserved in an isolated Git checkpoint at
`965f41760ee112bab4a45a74f52535eb62d3492d1917f21464120c2848393582`.
The readiness correction and qualification source are at
`e93dbee0ed754e046ef90cc13594a37fb0492fab27787cbf4adb0d3e3207cce3`.
The write scope is `crates/host`, `crates/ingress`, `Cargo.lock` and this
evidence file. The one-shot CLI remains an adapter over the existing kernel
and deployment contracts.

The current patch is uncommitted on branch `symphony/RD-4`; checks below are
bound to base Git head
`5cb8c0ff2491712706600bb32a7d94eff1163e71c063de9a54c550bc7031c06c` plus the
working-tree diff. The controller must record the resulting commit and rerun
all checks after committing.

This checkout uses PR #74 as the pinned RD-3 development stack. The
implementation is limited to the resident-host extraction plus a bounded
gateway-authentication and replay slice. Full RD-4 OIDC/JWT provider
qualification, concurrent signed Travel/Invoice qualification, streaming,
restart recovery and performance acceptance remain open gates.

## Implementation

`crates/host/src/lib.rs` now owns the existing deployment loading, signature
verification, route registration, per-request authentication and execution
operations as `ResidentHost`. A loaded host retains one Wasmtime engine and
verified component registry for its lifetime. `HostOperation` covers the
existing run, resume, deliver and cancel command contract. The binary in
`crates/host/src/main.rs` is a thin one-shot adapter over that API, so existing
CLI behavior and process boundaries remain available.

`fastgentic-ingress` loads resident hosts for the normal and health deployment
at startup and dispatches HTTP requests directly. Ordinary `/invoke` and
`/resume` requests no longer spawn `fastgentic-host`; Cloud Run's existing
`fastgentic-cloud-job` binary and its scheduler subprocess behavior are
unchanged. HTTP requests require a bearer credential whose SHA-256 digest is
bound to an expiring deployment identity; optional revocation digests are read
on every request. Provider identity authorization and tenant/store checks run
for every request, including resume. Invocation requests require a bounded
idempotency key, scoped to tenant, actor, route and contract, and map to a
durable deterministic execution ID. Tenant-specific execution stores can be
selected with `execution_stores`. Ingress reads the bounded readiness request
from the image inventory and keeps the verified bytes alongside the resident
health host. The temporary projection directory stays alive for provider
secret files. Per-token request admission uses a bounded one-second rate
window in addition to the concurrency semaphore.

Process topology for this slice is therefore:

| Path | Before | After |
| --- | --- | --- |
| ingress invocation | ingress + one host child per request | ingress + resident normal host, bounded concurrent connections |
| readiness check | ingress + one host child per check | ingress + resident health host |
| one-shot CLI | one host process per CLI command | unchanged |
| Cloud Run scheduler job | job process, HTTP client and existing `psql` tick | unchanged |

No obsolete supported launch path was removed. The large host implementation
was moved from the binary into the reusable library. The one-shot adapter is
70 lines versus 410 lines in the pre-change binary. The resident library is
753 lines, including the generic authentication, replay and tests; it is one
local reusable dependency of the ingress package. The ingress binary grew from
299 to 440 lines because it now owns bounded connection admission, rate
limiting and request authentication rather than a subprocess relay.

## Worker checks

Environment: Apple Silicon macOS checkout, Cargo 1.97.0, rustc 1.97.0,
`CARGO_BUILD_JOBS=1`, `TMPDIR=$PWD/target/tmp`,
`CARGO_TARGET_DIR=$PWD/target`, all dependency resolution offline.

- `cargo fmt --all -- --check` — passed.
- `cargo check --offline -p fastgentic-host -p fastgentic-ingress --features fastgentic-ingress/cloud-jobs` — passed.
- `cargo clippy --offline -p fastgentic-host -p fastgentic-ingress --features fastgentic-ingress/cloud-jobs --all-targets -- -D warnings` — passed.
- `cargo test --offline -p fastgentic-host -p fastgentic-ingress --features fastgentic-ingress/cloud-jobs` — passed: 3 host tests, 1 ingress auth-parser test and 2 cloud-job tests.
- `git diff --check` — passed.

The first host/ingress test build took 4:08 with one build job. The subsequent
Cloud Run feature test took 1:05. Execution timing, memory and CPU baselines
remain open.

## Prior isolated checkpoint qualification (historical, pre-authentication repair)

The checks used Rust and Cargo 1.97.0 on macOS `aarch64`, one Cargo build job,
and isolated target and temporary directories.

The following signed-image hashes and HTTP receipts belong to the earlier
resident-host checkpoint, not to this working-tree head. They are retained as
historical evidence only and do not prove the new bearer/replay contract.

- `cargo build --locked --offline -p fastgentic-host -p fastgentic-ingress --features fastgentic-ingress/cloud-jobs` completed in 4m 01s.
- `cargo test --locked --offline -p fastgentic-host -p fastgentic-ingress --features fastgentic-ingress/cloud-jobs` ran both cloud-job tests. The other package test targets contain zero tests.
- `cargo clippy --locked --offline -p fastgentic-host -p fastgentic-ingress --features fastgentic-ingress/cloud-jobs --all-targets -- -D warnings` completed in 2m 08s.
- `cargo fmt --all -- --check` and `git diff --check` passed.

The native ingress binary SHA-256 was
`c922631f5455d902fc2e7fb82d47daa89a34fc37faab96c1ec56a23241437b61`.
The host binary SHA-256 was
`ff633f04212316692e12e779d3f6460d938472be6b39258678a9b70e53a89e45`.

A local HTTP client exercised the actual ingress binary with a synthetic,
signed WASI P3 echo fixture from the RD-3 kernel qualification. The component
SHA-256 was `81420562048259052a35b93323dc09f1b7191d33541f4fe6718ab36a877161ef`
and its signed envelope SHA-256 was
`ca1d35c9537212516af725b1a95e710d6e8515ff2d7904a0840a0781a1b15590`.
The fixture echoes the readiness JSON supplied by the synthetic image, so the
test exercises signed component verification, execution and HTTP readiness
handling. PostgreSQL and cloud infrastructure qualification are pending.

The image carried no host executable. `/live` returned 200 and `/health`
returned 200 twice, including after the verified probe file was moved out of
the image directory after startup. A degraded result returned 503. Startup
rejected the omitted probe inventory entry, a changed probe using the original
digest, and a 65,537-byte probe with a matching digest. The default sandbox
denied local socket binding. This test used a scoped macOS execution that
permitted temporary listeners, restricted outbound connections to localhost,
and allowed writes within the isolated test directory. Its script and receipts
are retained as `target/tmp/rd4-http-check.mjs` and
`target/tmp/rd4-http-receipt.jsonl` in the qualification checkout.

The signed Invoice fixture was invoked twice through the same resident ingress
process. Both calls returned HTTP 200 and `{"approved":true}`. The portable
component SHA-256 was
`6cbb509b02c28a0c147c337feddba54c3789829e537fa602e02e616c1ddf66c7`.
In a separate fixed-principal profile, the signed Travel fixture returned HTTP
200 twice with identical runnable checkpoints for step 1 and `train-1840`.
Its portable component SHA-256 was
`9babc7e54f2b3df8ac2b057da74b31c6505402fcef1430021624248cb10665da`.
Both fixture images used the same ingress binary and contained no host
executable. The Travel check initially expected the wrong case for the
response key. The focused rerun with the correct `runnable` key passed and
its receipt is in `target/tmp/rd4-travel-http-receipt.jsonl`.

## Security and acceptance status

The resident API retains the configured CLI identity path for the one-shot
adapter, while the HTTP path now requires an expiring digest-bound bearer
identity and revalidates delegated grants, expiry, revocation and tenant
matching per operation. Concurrent HTTP requests are admitted through a
bounded semaphore and per-token rate window, then handled in separate resident
tasks. Replay keys are
durable through the execution store and mismatched input is rejected.

The real OIDC/JWT exchange, two-tenant signed HTTP test, streaming, durable
wait/resume, process restart recovery, wrong-resource and cross-tenant
isolation tests remain open. The new unit tests are contract-level checks, not
end-to-end signed application evidence. Current existing image fixtures do not
yet carry `bearer_sha256`/expiry bindings or per-tenant execution stores, so
they cannot be called qualified after this fail-closed change.
An optional one-shot Travel and SQLite attempt reached its 45-second cold
debug deadline before creating a database. It supplies no recovery evidence.
Linux amd64 musl linking and the existing signed deployment image smoke still
require execution against the ingress binary that now links the resident host.
Audit persistence and a measured p50/p95 rate/performance baseline are also
open; no synthetic timings are claimed. Independent review of the exact draft
head is required. The visual gate is
inapplicable to this code-only slice.

## Rollback

Rollback is a source-level revert of the host library dependency and ingress
dispatch wiring. Existing deployment files and signed artifacts are unchanged.
The one-shot CLI remains available as the compatibility fallback while the
resident path is qualified.

## Local recovery after RD-3 export

The recovered resident host and ingress work was applied locally on
`5b12126c89da836e6b33c8b7e1290c8c26fb21b21969886cbc0b8a6cdcb420d9`.
The host now includes every configured per-tenant store in its infrastructure
route policy and denies unmapped identities in per-tenant mode. A new host
unit test confirms that unmapped identities cannot enter the ordinary
invocation path. The [resident host ADR](../adr/0037-resident-host-ingress.md)
records existing direct dependency use. The kernel and host resolved package
inventories remain at 170 and 171 respectively.

With Rust 1.97.0, the local locked/offline host and ingress test command
with `fastgentic-ingress/cloud-jobs` passed four host tests, two cloud-job
tests and one ingress test. The equivalent all-targets Clippy command with
warnings denied passed, alongside formatting, native dependency and WIT
boundaries, and the constitution check. Hosted checks were not started for
this local batch. Full resident HTTP, identity exchange, streaming, restart
and performance qualification remain open.

### Signed one-shot host smoke

On local source commit `ce0fdf8`, two synthetic tenant identities completed
different signed WASI P3 capabilities using `fastgentic-host run`, with the
same deployment and separate mounted SQLite storage. Neither tenant store
route set the explicit infrastructure flag. The per-tenant store policy
registered them from their bindings. The greeting returned `HELLO ADA`;
the echo returned `42`. Read-only SQLite inspection found only the owning
tenant's completed execution in each database. A cross-tenant
`fastgentic-host resume` returned `Unavailable` with no response payload.

The smoke used retained SQLite provider WASM signed locally with a public
synthetic test key, plus the signed greeting and rebuilt kernel echo test
artifact. The first output assertion expected mixed case but the greeting
fixture deliberately uppercases its output. Checking the correct case on the
recorded result passed. Each CLI invocation started its own process. This
qualifies signed route and tenant-store selection; the resident HTTP gateway,
OIDC, streaming, durable wait/recovery, concurrency and performance gates
still need separate evidence.

| Fixture | SHA-256 |
| --- | --- |
| Greeting | `0c88b538281ecbea9de06c220b7d25640cbc556bba0b518b34179a67216d8eeb` |
| Echo | `a1571fd72755a439f71987142c78e40c86fca2dbb55e2e497654ee52d064575c` |
| SQLite provider, same WASM signed separately for each tenant | `cec51baec8fa3d449c284339a5f3e68a4d08c2c11d155d670726d99c3285c474` |

### Resident HTTP qualification

The opt-in ingress test used the real Hyper request handler, a single
loopback listener per host lifetime and the signed greeting, echo and
SQLite artifacts above. It constructed the host from disposable operating
configuration with separately mounted tenant stores and synthetic bearer
digests. It did not use Cloud Run image preparation or a third-party
identity service.

The test first confirmed that `/health` checked signed readiness of both
tenant stores. Concurrent authenticated HTTP calls returned a completed
greeting and a runnable echo checkpoint. The same idempotency key produced
different tenant execution IDs, a replay returned the original receipt, and
the same key with different input was rejected. The gateway rejected a
cross-tenant resume, a wrong route and an expired bearer. Recreating the
gateway and resident Wasmtime host over the same databases preserved the
greeting receipt and the echo checkpoint. Resuming the echo returned
`42`. Adding the token digest to the live revocation file blocked further
calls. The test took 120.44s including both cold host initializations. It
does not establish process-restart, streaming or latency percentiles.

Reproduce with an operator-signed two-tenant deployment containing
`greet`, `echo`, and the two store bindings. The local fixture copy is in
`target/rd-3-recovery/rd4-signed-http-fixture` in the original workspace.
The test rewrites file grants to fresh directories and starts its own
ephemeral loopback listener.

```sh
FASTGENTIC_RD4_FIXTURE_DIR=/path/to/rd4-signed-http-fixture \
  cargo test --offline --locked -p fastgentic-ingress \
  --features fastgentic-ingress/cloud-jobs --bin fastgentic-ingress \
  signed_resident_http_replay_isolation_and_reload -- --ignored
```

The default workspace sandbox denied loopback binding. The test passed with
local loopback access. The full native CLI suite also passed all 22 tests
with loopback access. The image configuration validator now accepts
digest-and-expiry bearer bindings and rejects a raw bearer field. The
production image packager still selects public routes from a single input
application and requires its existing qualified external durable-store
profile. A signed multi-application image and independent review remain
open.

### Multi-application image and process restart

The native CLI staged a Cloud Run build context offline with signed greeting
and echo application routes, two separately signed provider routes with the
qualified PostgreSQL profile digest `ab611cc85c019eec24f5a5a1a449daa0ff13319aaae8c2aaac95d1c13fbb0ce3`,
and two tenant-specific store bindings. Both explicit public aliases and
all staged file hashes matched the generated inventory. The context release
stamp was `4a3bd8fb7269f2667066e355a5801298897b235054b9043f67502ec489d38cdf`.
A negative packaging attempt redirected the second tenant to the first
tenant's binding. It was rejected before creating an output directory.
The single-store compatibility case staged its legacy health deployment
and all inventory hashes matched.

Commands used the local Rust 1.97.0 CLI and
`fastgentic package greet.wasm --target cloud-run -o <context>`.
The context contains retained pinned Linux binaries, with synthetic
operations roots and no real cloud credentials. Staging does not qualify
those binaries against a live PostgreSQL service. No image was deployed.

The loopback fixture test now runs the resident handler in a child process,
kills it after writing a durable checkpoint and receipt, and starts a new
child against the same tenant databases. The new process returned the
original replay receipt and completed the checkpoint. Both tenants, signed
store readiness, concurrent requests, route denial, expiry, revocation,
cross-tenant denial and replay-conflict tests passed in 153.64s including
both cold starts. The harness uses signed WASI P3 fixtures and actual HTTP
requests with synthetic credentials. It bypasses the production image
startup and secret projection.

```sh
FASTGENTIC_RD4_FIXTURE_DIR=/path/to/rd4-signed-http-fixture \
  cargo test --offline --locked -p fastgentic-ingress \
  --features fastgentic-ingress/cloud-jobs --bin fastgentic-ingress \
  signed_resident_http_replay_isolation_and_restart -- --ignored
```

The local CLI, host and ingress suite passed 23 CLI unit tests, two Travel
unit tests, five CLI integration tests, and seven host and ingress unit
tests. The signed loopback test ran separately. Formatting, Clippy,
native architecture, vendored WIT and constitution checks passed.
Streaming, production identity exchange, live deployed image qualification,
audit retention, a measured warm performance baseline and independent
review remain open.

### Local receipt streaming

On the local RD-4 integration branch after `d5906b5`, the signed loopback
suite passed in 190.99 s, including two cold starts. A checkpoint emitted
a runnable receipt and a completed receipt with the same execution ID,
increasing revisions and output `42`. The same run exercised concurrent
greeting and echo invocations, two isolated SQLite stores, process kill
and restart, expiry, revocation, wrong route and replay conflict. Twenty
warm idempotent JSON replays measured p50 25.92 ms and p95 28.48 ms. The
resident process RSS was 103952 KiB after sampling. These Apple Silicon
debug measurements cover local resident replay and its signed store
lookups. Fresh execution and deployed PostgreSQL latency require
separate measurements.

The subsequent revision adds stale-cursor protection, execution status and
revision-checked cancellation. Their signed HTTP qualification is reported
separately. See the [resident host ADR](../adr/0037-resident-host-ingress.md)
for the receipt contract.

The signed HTTP test passed on `c4b190e` in 243.10 s. A foreign
tenant could neither read nor cancel the target execution. Its owner could
read the unchanged runnable receipt and cancel at its current revision.
A stale resume was rejected. Under concurrent Linux cross-build load, the
same 20-request replay measurement was p50 193.56 ms and p95 347.13 ms,
with resident RSS 63120 KiB. These debug samples vary with build load and
process memory pressure. A controlled release-mode baseline remains open.

## Resident gateway acceptance candidate

The local code candidate is `35f56f77274c7931b09875d1a48905ca77ae81709441c5d1f47fd725ab52c9dc`.
It includes the repairs from independent reviews of `57c1c4d` and
`446d205`. The production listener reaps completed tasks while accepting
connections and bounds pre-header sockets. Bearer requests have a global
admission budget and a stable authenticated identity budget. Invocation,
discovery and replay check current signed grants. Configured revocation
also applies to the SDK and durable-store service identities.

| Qualification | Result |
| --- | --- |
| Signed SQLite HTTP | Greeting and fixture echo used one listener and separate tenant stores. Concurrent invocation, discovery, streamed receipts, durable hard restart, idempotent replay, conflict, wrong route, cancellation, stale revision, expiry and revocation passed. An independently authenticated producer woke a waiting execution; the owner resumed it and received the persisted event. An out-of-tenant producer with the same delivery scope and an owner without the delivery scope were denied. The signed wait fixture SHA-256 is `7aa753f9be4d5f1f30d4ee51570c51349d1e5275744155a4be37fd2020df0761`. |
| Signed Vault issuer | Vault 1.20.2 issued assertions for two tenants. The signed WASI P3 verifier checked subject, audience, issuer, session and grants. Renewal preserved an admitted replay. An assertion with reduced grants could neither discover the saved capability nor read its previous receipt. Tampering, wrong binding, expiry and issuer-session revocation were denied. Provider SHA-256 `b82cfcdcfc0296eb2abe7f6020f803c5a16f481208999ba9992cb8088c6ddecc`. |
| Linux and PostgreSQL | The Linux amd64 musl ingress SHA-256 `b306c72ccf5d1b79c24832d3cea0119dbb30a20d91d4632081eceb4bb0d839ae` booted in local Docker with a packaged ingress inventory, mounted test credentials, and two PostgreSQL 16.16 databases over TLS and SCRAM. Both application signatures and both store health checks passed. Two unrelated applications ran concurrently. After a hard container stop, the original replay matched byte-for-byte and the other tenant's checkpoint completed with `42`. Independent SQL queries counted 21 execution rows for Acme and one for the other tenant. |
| Linux performance | Twenty fresh invocations measured p50 1041.02 ms and p95 1097.85 ms. Twenty warmed replays measured p50 259.72 ms and p95 267.43 ms. Docker reported one ingress process and 94996 KiB RSS. The local x86-64 container ran under emulation on an Apple Silicon host. The sample includes repeated PostgreSQL TLS and SCRAM connections. |
| Signed SDK and browser | The SDK uses cached resident hosts for workspace, observation, workforce and streaming profiles. Chromium 159.0.8154.6 repeated the signed Travel case through the existing browser bundle, including authorized discovery, denied discovery, stale-state clearing, keyboard, contrast and reflow. Eight light and dark screenshots used the same browser bundle SHA-256 `caba03947e0d8fed51aff31e1511ba46fc06fe860b25f35243b2e29534ecdf92`. Two successive real signed AG-UI runs on the same SDK listener returned `edge-a` through the retained network adapter and nested SQLite topology lookup. |
| SDK | Node 24.18.0 ARM64 built the unchanged SDK and passed all 47 tests. |

The container test runs the production ingress entry point on a scratch test
image with temporary writable state and fixture certificates. Its final run
used the release build from `4831878`. The subsequent commit changes an SDK
borrow and adds a unit test. Local fixture setup first exposed a read-only
`/tmp` issue and then PostgreSQL's loopback trust rule, which the signed
provider rejected. The SCRAM rerun passed. One earlier live sample stopped
during measurement after the host slept. The controlled rerun completed
all 40 requests. The dated log retains receipt summaries and independent
per-tenant row counts. The fixture removed its temporary containers and
databases after sampling.

The ordinary guest-target build of the Vault provider imported Preview 2
through the pinned TLS implementation and failed ABI admission. The
existing checksum-pinned `scripts/pr10/build-native-tls.py --identity`
build passed with 19 WASI P3 imports after bringing its isolated base64 lock
in line with the workspace. The kernel's P3-only gate remained active.

Qualification used Rust and Cargo 1.97.0. Run `cargo fmt --all -- --check`,
`cargo clippy --offline --locked -p fastgentic -p fastgentic-host
-p fastgentic-ingress --features fastgentic-ingress/cloud-jobs --all-targets
-- -D warnings`, `node scripts/orchestration/check-constitution.mjs`,
`python3 scripts/check-native-boundary.py` with the pinned P3 tools, and
`npm test` from `sdk`. Signed HTTP tests use the ignored native ingress test
and a provisioned signed fixture. The native suite also passed with local
loopback access after the default sandbox denied three test listeners.
The logs, fixture scripts and browser
captures are retained in the local workspace under `target/rd-3-recovery`.

The shared gateway discovers and runs signed definitions without
application-specific native changes. The browser uses the same Travel
definition and presentation digest, and the runtime exercised two unrelated
routes without a kernel change between invocations. The SDK removed native
subprocess creation and per-request JSON files for execution operations.
The file-based one-shot CLI remains a supported operator path. RD-7 owns the
canonical conversation and action stream, RD-8 the shared presentation
catalogue and RD-10 independent protocol-client parity.

### Final readiness and review

The independent local reviewer accepted `35f56f7` after verifying the
current grant and replay checks, bounded connection handling, SDK discovery
and dispatch, configured revocation, and single-resident readiness. The
legacy Linux image initially exposed an exclusive-resource conflict between
the execution host and its second health host. The repair uses the
execution host for typed store readiness and removes the duplicate
deployment from new images. Legacy readiness requires healthy and ready.
Per-tenant readiness retains its ready check. Both use the signed provider
response and schema checks.

The final single-store build context with a signed fixture actor verifier
has release stamp `44ee2a135a9eb4e0651485fcd3586a472915c29d579dd237883adc713b6d45d4`.
It booted under local Docker using Linux ingress SHA-256
`4068df9245a230f168561b2d1683c042b6e13dabd206f5b1df7e25949a97fd21`.
The typed PostgreSQL health check returned ready and the authenticated
greeting completed. The signed SQLite matrix also passed after the
single-resident readiness repair in 113.09 s. The final Chromium replay
at `4e15476` verified the SDK discovery changes. The readiness commits
after that revision change ingress and store probing only.

On 15 December 2026 the owner confirmed automated Cloud Run scheduling
across multiple principals in RD-15. The current cloud job resumes
executions owned by its configured caller. RD-4 qualifies durable
wake, resume and recovery through authenticated ingress. Hosted checks,
protected merge and cloud deployment remain separate.

The same final Linux ingress booted a two-tenant image
`sha256:61a48bba0ccb6503887861755fef83c227f45491bd99d95c57f35149e0412874`.
Concurrent invocation, both readiness probes, hard restart, wrong-tenant
status denial, durable replay and checkpoint completion passed again.
Fresh calls measured p50 1061.36 ms and p95 1138.42 ms. Replay measured
p50 268.54 ms and p95 273.63 ms. Each sample comprised 20 requests.
The single process used 94868 KiB RSS. Independent SQL reads again found
21 execution rows for Acme and one for the other tenant.

The final native suite, formatting, Clippy, native dependency boundary,
vendored WIT, constitution links and redacted secret scan passed. The
candidate is accepted locally.
