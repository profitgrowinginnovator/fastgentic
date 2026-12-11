# PR-20 progress — execution inspection

Status: incomplete. The instruction file remains in `prs/`. Recorded 2026-12-11.

The initial inventory found an unborn `master` branch with the entire repository untracked. PR-00 through PR-19 instructions are in `prs/done/`; PR-19 evidence describes the completed federated visitor qualification and its recovery limitations. No baseline commit, branch comparison or frozen executable is available in this checkout. Existing files and business data are preserved.

The existing signed SQLite provider exposes owner/tenant-scoped `inspect_effects` with 32-row lexicographic pages. The travel centre already consumes it. This change adds an SDK collector for that contract and `ExecutionDetail@1` to the React presentation catalogue. The collector bounds pages, propagates cancellation, refuses revision drift, duplicate/out-of-order IDs, empty continuation and invalid page shapes. It returns no partial result on failure. It projects only effect ID, target and journal state, discarding privileged receipt fields and input digests. The view uses escaped text, accessible table headings and explicit unavailable metrics. Receipts are not labelled business success.

The callback must use an authenticated read-only transport and reauthorise every request. It must honour AbortSignal and enforce its own request deadline. The collector does not grant authority. Revision equality follows the existing provider contract; it is not a transactional snapshot of concurrent journal writes at the same execution revision.

## Validation

Environment: macOS ARM64; Rust/Cargo 1.97.0; Node 24.18.0 for passing tests. SDK dependencies restored from the existing lockfile using `npm ci --offline --ignore-scripts` (exit 0). That command ran under Node 20.11.0 and reported React Native engine warnings. No dependency versions changed.

| Command | Outcome | Evidence |
| --- | --- | --- |
| `cd sdk; node node_modules/typescript/bin/tsc -b packages/client packages/react packages/react-native` | Exit 0 after restoring missing dependencies | [Build](pr-20/sdk-build.log) |
| `cd sdk; /Users/maarten/.nvm/versions/node/v24.18.0/bin/node --test tests/*.test.mjs` | Exit 0; 36 passed, including four new inspection cases | [Tests](pr-20/sdk-tests-node24.log) |
| Same tests using SDK shell's Node 20 | Exit 1; three existing tests require Array.fromAsync | [Initial run](pr-20/sdk-tests.log) |
| Prettier check on inspection source, schema registry and tests | Exit 0 | Terminal output |
| `cargo fmt --all -- --check` | Exit 0 | Terminal output |
| `python3 scripts/check-native-boundary.py` | Exit 1; qualified P3 Cargo wrapper unavailable | Toolchain blocker below |

The qualified wrapper selects nightly-2026-12-05-aarch64-apple-darwin under `/private/tmp/fastgentic-p3-qualification/rustup`. `python3 scripts/cargo-v4.py --version` exits 1 attempting to download the channel checksum from static.rust-lang.org; DNS resolution fails. No substitute WASM integration run or digest preservation is claimed.

The new tests use isolated callback fixtures and server-rendered React. Invoice and network IDs exercise reuse of the contract; they are not invoice/network runtime integration evidence.

## Open acceptance gates

All mandatory final PR-20 gates remain open: authenticated explorer transport and browser integration, execution graph and cross-firm correlation, live subscriptions/resync, protocol/artifact/metrics inspectors, signed definition download, scenario manifests and engine, autoplay and role takeover, isolated single-command launcher, full baseline/complex browser journeys, every scenario branch, buyer/seller crash recovery, security/ACL browser negatives, real model and independent protocol qualification, responsive/accessibility screenshots, timings, deployment/rollback documentation, and full native/security/SBOM/licence/provenance regression checks. No host/compiler changes or external deployment were made.

Next: connect this view to the existing authenticated history adapter, qualify against real signed invoice and network/travel executions, and add independent browser tests. Restore the qualified P3 environment before claiming integration results.

Additional workspace checks: `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` fails compiling the existing PostgreSQL provider: E0599 for `SaslMechanisms::any`, `Fields::next`, and `DataRowRanges::next`; the log identifies incompatible fallible-iterator versions. [Clippy output](pr-20/clippy.log). No PostgreSQL source or dependency change was made in this slice. `cargo test --workspace --locked --offline` was also invoked and was still compiling at handoff; no passing result is claimed. [Output](pr-20/rust-tests.log) is retained. These checks use installed Rust 1.97, not the unavailable qualified P3 wrapper.

`cargo audit --offline` is unsupported by the installed tool (exit 2). The corrected `cargo audit --no-fetch` exits 1 with three vulnerabilities in the existing lockfile; [cached advisory output](pr-20/cargo-audit-cached.log). Cached results do not establish current advisory coverage. Dependency remediation and compatibility qualification remain open rather than updating locked versions without integration evidence.

## Second slice — authenticated SDK inspection

Added the fixed `/effects` operation to the existing packaged loopback SDK transport. It uses the same authentication, Origin/Host checks, bounded request body, observation deployment, owner/tenant enforcement and generic subprocess deadline as `/history`. The operation is selected by the server, never from caller input. The route retains the existing denial for workspace-deployment profiles and non-default principals. Responses are validated and projected to metadata on the server before reaching the browser, even if the observer has richer signed grants. This changes the CLI transport, not the kernel or compiler.

`FastgenticClient.inspectEffects` now binds the collector to this authenticated route and refreshes credentials for each page. `FastgenticExecutionInspector` loads the current execution, supports explicit refresh and imposes a 30-second total read deadline. Client/execution changes hide the preceding snapshot synchronously and cancel the preceding request. The provider's credential callback identity must change when switching principals; the component cannot detect credential changes hidden behind an unchanged callback. Existing business views are untouched.

| Command (repository root unless stated) | Expected / observed | Exit | Evidence |
| --- | --- | --- | --- |
| `cargo test -p fastgentic --bin fastgentic inspection_tests --locked --offline` | Two tests: operation injection rejected; privileged fields stripped; malformed pages rejected. Both pass. | 0 | [Rust tests](pr-20/inspection-rust-tests.log) |
| `cargo clippy -p fastgentic --bin fastgentic --locked --offline -- -D warnings` | CLI and native dependencies checked; no warnings. | 0 | [Clippy](pr-20/inspection-clippy.log) |
| `cargo fmt --all -- --check` | Formatting passes. | 0 | [Formatting](pr-20/inspection-fmt.log) |
| `node sdk/node_modules/typescript/bin/tsc -b sdk/packages/client sdk/packages/react sdk/packages/react-native` | All SDK packages build. | 0 | [Build](pr-20/inspection-build.log) |
| `cd sdk; node --test tests/*.test.mjs` | 38 tests pass, including per-page credentials, HTTP denial and pre-request cancellation. | 0 | [SDK tests](pr-20/inspection-sdk-tests.log) |
| `node sdk/tests/inspection-browser.mjs` | Chromium exercises the React inspector over intercepted HTTP fixture responses; refresh, execution change, principal purge, denial, redaction; no page errors. | 0 | [Browser](pr-20/inspection-browser.log) |
| `cd sdk; node node_modules/prettier/bin/prettier.cjs --check packages/client/src/index.ts packages/react/src/index.tsx packages/react/src/inspection.tsx tests/inspection.test.mjs tests/inspection-browser.mjs` | Changed TypeScript and browser tests formatted. | 0 | [Prettier](pr-20/inspection-prettier.log) |

These commands use `/Users/maarten/.nvm/versions/node/v24.18.0/bin/node` explicitly where the shell selects Intel Node 20. The first browser attempt found Intel esbuild from the earlier install. Running `npm ci --offline --ignore-scripts` through the ARM64 Node 24 npm CLI restored ARM64 packages without lockfile edits (exit 0, [install](pr-20/inspection-npm-ci.log)). Chromium initially failed macOS MachPort setup inside the sandbox. The authorised rerun outside the sandbox passed. The browser script intercepts its fixture origin; no external service, identity account or paid model is used.

The previous whole-workspace Rust test command has now finished with failure: WASM guest export flags were passed to the native Apple linker (`ld: unknown options: --export=…`), in addition to the PostgreSQL iterator build issue. See [whole-workspace output](pr-20/rust-tests.log). The focused native CLI tests above avoid pretending that guest packages are native test executables. Full prescribed component integration still requires the qualified P3 environment.

Acceptance remains partial: the SDK view is connected to a concrete authenticated route, and its browser lifecycle is tested with fixtures. The route has not been exercised end-to-end against a signed history provider in this checkout. No application/profile/host digest is claimed for these isolated tests. No inference, multi-firm showcase, deployment or complete explorer gate is qualified. PR-20 remains in `prs/`.

## Extended implementation and qualification (ongoing)

The pinned P3 environment was restored with checksum verification; all source
example variants now build with real P3 WASM. A missing historical runtime-pin
file was restored from the independently matching PR-19 binary evidence and
installed inventories. New source binaries are separately staged and explicitly
pinned in [source-runtime.json](pr-20/source-runtime.json); historical release
pins are retained. See [ADR](../adr/0020-showcase-qualification.md) for the security
patch, compatible schema-library update, optional workforce SLA and isolation.

Verified additional gates:

- Complete native release regression command `RAYON_NUM_THREADS=4 cargo test
  --workspace --release --locked --offline`: exit 0 after preparing the actual
  compiler, delegation, invoice and local infrastructure fixtures. 35 tests pass;
  five opt-in diagnostics remain ignored by their existing declarations. Exact
  names/reasons are retained in [native regression log](pr-20/native-release-regressions.log).
- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`: exit
  0. [Clippy](pr-20/full-clippy.log). Native allowlists and WIT-copy checks pass.
- Fresh RustSec audit of Cargo.lock reports zero vulnerabilities; all three npm
  audit trees report zero vulnerabilities. [RustSec](pr-20/security-audit-current.json),
  [SDK](pr-20/sdk-audit-current.json), [federation](pr-20/federation-audit-current.json),
  [travel](pr-20/travel-audit-current.json). This audits the patched source lockfile,
  not the historical released executables.
- Repository source secret scan: 2064 files, zero findings with Gitleaks 8.30.1.
  [Scan](pr-20/source-secret-audit.log). Rerun after final evidence changes.
- The same explorer reads real signed invoice and network execution stores.
  Chromium verifies parent/child relationships, metadata against independent
  SQLite reads, tenant/actor denial, scope denial, source/signout purge, search,
  desktop/mobile presentation and byte-exact signed canonical-definition download.
  [Patched-runtime integration](pr-20/explorer-source-integration.log).
- The declarative scenario runner drives real authenticated invoice and network
  invocations. Each fixture has two actual executions, four durable synthetic
  audit records and zero replay invocations. [Scenario integration](pr-20/scenario-integration.log).
- An actual owned buyer gateway is SIGKILLed and replaced. Its complete waiting
  record remains unchanged, the PID changes, and the old session returns 401.
  This is explicitly a gateway restart; no persisted guest stack is claimed.
  [Owned restart](pr-20/buyer-owned-restart.log).
- A real signed workforce profile exercises a bounded 15-second claim SLA on a
  newly provisioned isolated database. Expired access and omitted-profile bypass
  are denied; an eligible supervisor reassigns to Bob; unqualified reassignment
  fails; the original waiting execution remains unchanged. No host OS clock change
  or production migration. [SLA qualification](pr-20/workforce-sla-integration.log).

The fresh complex five-role journey exposed and corrected actual missing paths:
the legal test module previously executed its CLI on import; the review UI only
supported one enquiry although the flagship required two independently approved
questions. The corrected UI supports the optional covenant enquiry. Original
failed fixtures and completed attestations were retained. A fresh transaction now
has an actual original buyer wait/restart, two genuinely countersigned enquiries,
and seller certificate/covenant decisions. Its remaining qualification continues
in [complex-v2-resumed.log](pr-20/complex-v2-resumed.log). Do not infer final
exchange/completion acceptance until the command and authoritative verifier finish.

A single local launcher, static entry hero derived from implemented catalogue
counts, scoped operator explorer, pinned source-runtime staging and owned process
controls have been added. Full launch/recovery, autoplay, remaining scenarios,
telemetry, visual and release acceptance are still being completed; this section
is progress evidence, not PR closure.

### Completed complex transaction and bounded observer measurement

`examples/federation/visitor-check.mjs target/pr-20/complex-v2 target/pr-20/source-install/bin --resume-negotiation` exited **0** with the explicit source-runtime environment above. See [complex-v2-negotiation.log](pr-20/complex-v2-negotiation.log). This is continuation of the same retained case after the documented harness fixes, not a new uninterrupted cold-start claim. The final independent verifier observed two client decisions, two verified lawyer signatures, two matched remote acknowledgements, two estate milestones and four local completion events. Revision 2 was £615,000, agreed case day 32. Exchange preceded completion; key release occurred once, then simulated registration. Earlier `complex-v2-resumed.log` records the actual redline, independent peer approval, both enquiries and buyer gateway restart. No business database was edited to advance this journey. A combined fresh run including the new seller restart and browser fraud controls remains to qualify.

`node examples/showcase/autoplay-check.mjs` exited **0**. [Control evidence](pr-20/autoplay-controls.log) verifies actual Chromium requests stay unsent while paused, resume once, pause on takeover, and cancel on context close. This isolated adapter test does not establish the full flagship autoplay acceptance gate.

`node examples/explorer/load-check.mjs target/pr-20/explorer-source-qualification` exited **0**: [bounded measurement](pr-20/explorer-load-serial.log), 12 real signed-provider graph reads, concurrency 1, p50 **12523.82 ms**, p95 **14325.47 ms**, zero durable writes. Includes native process/startup and local contention; no enterprise-scale extrapolation. Initial missing-cursor and concurrency-2 failures remain in `explorer-load.log` and `explorer-load-final.log`. The source-profile read lock rejects simultaneous reads; the adapter now returns explicit 429 for an already-active source rather than allowing a native lock error to become 503. Requalification of this admission change remains pending.

The launch, resume/reset, presenter and public-deployment design are documented in `examples/showcase/`. Public TLS, distributed isolation, container resource limits and live-cloud qualification are design work only; no external deployment occurred. New browser payment-safety forms call the existing signed `report_fraud` and `verify_payee` capabilities; their browser integration is pending. Sign-out clears the legal bookmark as well as the authenticated view. Scoped observer metadata now requests only model identity/status/token counts and versioned retrieval IDs; raw receipt bodies, generated text, citation text and reasoning remain excluded. Its actual receipt comparison is running and is not yet claimed passed.

`FASTGENTIC_CRASH_HOST=target/pr-20/crash-build/release/fastgentic-host FASTGENTIC_CRASH_OUTPUT=target/pr-20/crash-cases python3 scripts/probe-durable-crash.py` completed all five real SIGKILL boundaries: [log](pr-20/durable-crash-boundaries.log). Before intent resumed once; after intent and after effect remained waiting with no blind replay; after receipt resumed from the receipt; after checkpoint remained completed. The instrumented binary was built in a separate Cargo target, leaving the explicitly pinned qualification host unchanged. This fault-injection fixture is not a production binary.

The real model metadata comparison now passes: [log](pr-20/model-metadata-qualified.log), actual model identity digest `a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a`, 250 input tokens and 73 output tokens, compared independently to the persisted receipt. Generated text and raw receipts were excluded; monetary cost is unavailable. Initial read failed on the wrong non-durable profile, then with the default 10-million fuel budget; the observer now resolves the explicit workspace profile and uses a bounded 200-million fuel/60-second read budget. Business profiles were not modified.

Five responsive role screenshots and sign-out privacy checks pass in [registered-visual-privacy.log](pr-20/registered-visual-privacy.log). All five authenticated projections match the actual registered state, sequence 13 and one key handover. No browser page errors occurred. Sign-out removed the private bookmark and case region. Screenshots are in [screenshots](pr-20/screenshots/). Visual review found the initial mobile explorer graph compressing columns into one-letter fragments and a selected digest widening the page. The graph now has a horizontally scrolling minimum width, and the shell wraps long digests; a new mobile capture is required before the visual gate closes.

### Additional integration outcomes

- [Cold launch](pr-20/showcase-cold-launch.log): seven real local services ready after **956212 ms** including signed artifact preparation, model-cache verification and compilation. [Health and graceful-stop check](pr-20/showcase-cold-health-stop.log) exited 0: all seven returned 200, unauthenticated operator restart returned 401, listeners closed and ephemeral tokens were removed while state remained. [Warm resume](pr-20/showcase-warm-resume.log) exited 0: **145 ms** to readiness, same original host and source profiles, seven healthy services, complete graceful cleanup. These measurements used `--without-models` at serving time; advice preparation still exercised the pinned local models. They do not establish a public/cloud readiness claim.
- [Claim race](pr-20/claim-race-diagnostic.log) exited 0: two independent qualified browser claimants returned 429/200, with one persisted assignee at revision 1; the stale loser was denied after the winner settled. Initial missing-assets and short-wait failures are retained separately. The 429 is local gateway admission, not a second successful claim.
- [Independent MCP Apps](pr-20/invoice-independent-mcp-apps.log) exited 0 using the official SDK, sandboxed signed invoice form, actual browser user action and rejected stale replay. Recorded negotiated MCP version **2025-11-25** on eight requests. Startup connection attempts are separately recorded as transport failures with unavailable versions, rather than mislabelled protocol successes. No named Muse or personal-assistant vendor UI was tested.
- [Real-model/RAG evaluation](pr-20/real-model-injection-evaluation.log) exited 0, including malformed-upstream rejection and malicious-document holdout. Seed precision 1, recall 2/3 (three positive examples); holdout precision 1, recall 3/4 (four positive examples plus one negative). Covenant cases were false negatives in both sets. These observed limitations are not rewritten as successes; the showcase's deterministic evidence and human authority gates must remain mandatory. Citations were independently checked against versioned source bytes. The malformed-upstream case uses an isolated synthetic HTTP transport solely to prove rejection; it is not fresh inference evidence.
- [Observer admission](pr-20/explorer-admission-qualified.log) exited 0: two same-source concurrent reads produced one actual 200 and one explicit 429. Earlier generic browser requalification timed out under concurrent preparation because its 30-second UI budget was shorter than the bounded server query; the operator read budget is now aligned to 120 seconds. The failure and error screenshot are retained. Final mobile/browser requalification is running.
- [Store restore](pr-20/restore-qualified.log) exited 0: real SQLite backup of a quiescent synthetic invoice execution, restored to a separate directory with original signed artifacts, identical record and one execution. Resume of the already-completed execution was correctly rejected. Original state was retained. This is not a live multi-store disaster-recovery claim.

[SBOM](pr-20/sbom.cdx.json) inventories 864 lockfile entries; [source provenance](pr-20/source-provenance.json) records eight checksum subjects without claiming a signed/published attestation or a nonexistent Git commit. [Native license inventory](pr-20/native-license-inventory.json) covers 297 registry packages and collected upstream notice files in `target/pr-20/notices`; [JavaScript inventory](pr-20/npm-license-inventory.json) covers 524 locked entries. Four missing lockfile license fields were resolved against the three workspace LICENSE files and fflate's installed MIT LICENSE. Public redistribution/model licence compliance remains subject to the existing distribution process; this local evidence is not legal approval.

The final generic invoice/network browser rerun passed: [explorer-mobile-final-integration.log](pr-20/explorer-mobile-final-integration.log), signed observer component `00aa234e14758c86da8de8c55f540a2a0d634f889032acfa4f6e3f0d36af812e`, unchanged source host digest. Final mobile screenshots were visually reviewed after correcting column compression and page overflow. [Latest SDK tests](pr-20/sdk-complete-final-tests.log): 47 passed, 0 failed. [Native boundary](pr-20/native-boundary-final.log) and [secret scan](pr-20/source-secret-audit-final.log) passed; Gitleaks 8.30.1 scanned 2152 files with zero findings. Later supporting test/guide additions still require a final scan.

The first baseline browser fraud check found missing issued risk/verifier fixture credentials; it stopped before a hold or completion was invented. The roles and existing signed exports are now provisioned by new-session setup. The first corrected fresh flagship preparation then hit the existing 64 KiB canonical definition limit; removing redundant empty-protocol advertisements from browser-only exports keeps the limit unchanged. Neither failed preparation advanced production or retained transaction tables. Corrected fresh baseline and combined autoplay qualifications are running in separate new directories.

[Live protocol/reconnect qualification](pr-20/explorer-live-protocol-reconnect.log) exited 0 against the real signed invoice application: a newly created completed execution appeared through bounded live polling, actual independent MCP telemetry rendered version 2025-11-25 and `tools/call`, browser offline mode produced an explicit error, reconnect plus refresh resynchronised to the authoritative execution, and sign-out purged it. Zero page errors. The captured [disconnected state](pr-20/screenshots/disconnected-explorer.png) is an actual browser network failure, not a fabricated backend result. This inspector uses bounded authenticated polling, not an unqualified claim of server push.
