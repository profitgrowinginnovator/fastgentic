# PR-01 · Fastgentic Actions baseline

**22 December 2026, before pipeline changes.** On the 12 recent PR heads
where both required workflows finished green, the interval from the first
workflow creation to the last update was **13m35s median, 16m45s p95**.
Rust CodeQL alone took 19m33s median to execute. The public release path
succeeded twice, in **105m40s and 142m54s**. One needed two reruns.
Those figures describe different workloads. A fast SDK check says little
about time to merge or time to publish.

Start with a shadow change planner and keep all current gates. In parallel
with measuring cache reuse, move capacity detection and publication preflight
earlier in the design. A fast Linux PR path can coexist with full native,
signed release qualification. No workflows, rules, permissions, caches,
runners or product versions change in this PR.

## Population and method

[Source snapshot](https://github.com/profitgrowinginnovator/fastgentic/tree/6178b99a55e1f5430df5e78795116dffe60e20d6d9e755ebadabc50708a39bc6/.github/workflows)
is main. [PR 86](https://github.com/profitgrowinginnovator/fastgentic/pull/86)
has separate verified-tree reuse proposals. Some measured PR heads include
those proposals and other branch-only jobs such as installer-catalogue.
Reconcile that work before changing the planner. Earlier releases used
different workflows and runner policies.

* The 09:48 UTC run snapshot covers the latest 100 across events, created
  21 Dec 13:53:34 through 22 Dec 09:24:21 UTC, plus **all 33** returned
  main-branch Publish Fastgentic runs since 8 Dec. Three overlap. There are
  130 unique IDs and 141 attempts. Preserve both cohorts when comparing.
* [Runs](runs.tsv) freeze the workflow outcomes. [Jobs](jobs.tsv) cover all
  attempts from the following collection pass ending around 09:52. Two runs
  were open at the first cut. Model SDK had since finished its last job.
  Five installer jobs remained open at the second cut. Exclude open outcomes
  at the corresponding level. Times below use seconds and nearest ranks.
* Wall time is creation through final update, including queue, rerun gaps
  and cancellations. Retries sum attempt number minus one. Success divides
  green runs by all closed runs including cancellations. Skipped jobs
  never count as executed passes. Job results and workflow results differ.
* Of 1,338 job rows, **133** carry prior successes into reruns under new
  IDs. Each starts before its new creation timestamp and matches an earlier
  attempt by run, name, start, finish and outcome. Remove those copies,
  416 skips and five open rows. Of the remaining 784, 711 had an assigned
  runner and 73 were cancelled without one. Assigned execution spans start
  through completion including setup and cleanup. Job creation to start
  approximates runner queue and can include scheduler delays. GitHub does
  not expose the exact time a runner became eligible here.
* For unassigned jobs, observe cancellation minus creation separately.
  26 positive waits include 11 explicit hosted acquisition failures, 14
  operator cancellations and one unresolved cancellation. The other 47
  have zero or negative elapsed time from immediate cancellation or clock
  skew. Exclude them from wait distributions. Treating these jobs as
  instant starts would mask unavailable capacity.
* See [reproduction and data definitions](method.md), [failure ledger](failures.md)
  and [dependency graph](workflows.md). Run IDs and public check names
  suffice for audit. No raw logs, branch names other than main, actor
  names, machine identities, private labels or cache keys are included.

## Workflow wall time

| Cohort or workflow | Runs | Green | Failed | Cancelled | Open | Retries | Median | p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Latest 100 | 100 | 87 | 5 | 6 | 2 | 7 | 692 | 2,841 |
| ↳ CodeQL | 19 | 19 | 0 | 0 | 0 | 0 | 1,195 | 1,600 |
| ↳ Embedded SDK | 15 | 15 | 0 | 0 | 0 | 0 | 72 | 81 |
| ↳ Hosted mobile | 1 | 1 | 0 | 0 | 0 | 1 | 4,477 | 4,477 |
| ↳ Model SDK | 7 | 5 | 0 | 1 | 1 | 1 | 280 | 810 |
| ↳ Public CLI | 5 | 3 | 2 | 0 | 0 | 0 | 2,555 | 2,841 |
| ↳ Publish Fastgentic, all events | 27 | 21 | 3 | 2 | 1 | 3 | 476 | 6,023 |
| ↳ Qualify engines | 3 | 3 | 0 | 0 | 0 | 2 | 1,351 | 3,090 |
| ↳ Quality and security | 19 | 16 | 0 | 3 | 0 | 0 | 702 | 1,005 |
| ↳ Released quickstart | 4 | 4 | 0 | 0 | 0 | 0 | 370 | 509 |
| Main publication history | 33 | 4 | 16 | 13 | 0 | 6 | 2,730 | 30,851 |
| Deduplicated union | 130 | 90 | 20 | 18 | 2 | 11 | 902 | 13,340 |

Latest success was **87/98 (88.8%)**. Main publication workflow success
was **4/33 (12.1%)**. Two green runs only checked existing releases.
The final publish job actually ran seven times across six distinct main
runs, with two successes and five failures including retries. That gives
**2/7 executed jobs** and **2/6 runs reaching that job**. Upstream
failures still matter. There is no consistent release-intent identifier
across this history to establish the requested >95% SLO. A small sample
p95 often equals the maximum.

## Runner wait and execution

Union of both cohorts, assigned completed jobs. The last column isolates
the latest 100 runs. Times include failed and interrupted work.

| Label | Jobs | Queue median | Queue p95 | Execute median | Execute p95 | Recent queue p95 (n) |
|---|---:|---:|---:|---:|---:|---:|
| All | 711 | 3 | 136 | 229 | 1,505 | 113 (376) |
| Isolated, labels withheld | 20 | 99 | 773 | 271 | 2,374 | 759 (4) |
| macos-15 | 120 | 3 | 603 | 360 | 2,543 | 1,039 (37) |
| macos-15-intel | 46 | 3 | 432 | 903 | 2,046 | 432 (18) |
| macos-26 | 2 | 3 | 621 | 547 | 2,172 | 621 (2) |
| ubuntu-24.04 | 174 | 2 | 40 | 122 | 691 | 40 (84) |
| ubuntu-24.04-arm | 47 | 4 | 11 | 328 | 572 | 11 (19) |
| ubuntu-latest | 148 | 7 | 21 | 64 | 1,313 | 21 (148) |
| windows-11-arm | 77 | 2 | 33 | 175 | 922 | 21 (32) |
| windows-2025 | 77 | 2 | 9 | 174 | 1,176 | 9 (32) |

The 392 assigned main publication jobs had queue p95 **209s**.
Ten macos-15 jobs never acquired a runner (median 901s, max 4,070s)
and one macos-26 job expired at 901s. Thirteen isolated jobs waited
a median 8,654s before operator cancellation, up to 32,380s. The pool
withheld as isolated groups nonstandard labels and historical profiles.
These waits show unavailable service to the workflow. Operator cancellation
alone cannot establish a provisioning defect.

## Where work repeats

* **Compilation.** The standalone planner compiles as test and executable.
  The signed-source check also has test and executable forms. Release
  ingress, demo build, each of five demo qualifications, receipts, demo
  publication, production fixture, trace, preview and publish request
  separate distribution helper builds. Different feature sets, native
  hosts, test harnesses and signer trust are real boundaries. Count
  invocations as reuse candidates, not measured full rebuilds. The demo
  builder already supplies one prepared archive, fingerprints and a
  compilation cache. Each installer still assembles and exercises the
  signed Travel example. Extract reproducible common WASM and catalogue
  inputs only after proving byte identity across targets.
* **Tests.** Quality runs distribution tests and the CLI binary suite.
  The six installer jobs repeat distribution binary tests, while public
  CLI repeats cloud unit tests. Public CLI and Embedded SDK both run npm
  tests and package consumers. Rig library tests overlap across quality
  and native SDK with different features. Keep per-target integration,
  packaged CLI checks and real consumer coverage. In the latest sample
  47 successful installer orchestration test steps consumed 1,722 job
  seconds (median 25s, p95 113s), including compilation. Moving work
  off the critical path cannot save the sum of parallel durations.
* **Dependencies.** The security job installs cargo-audit from source.
  18 successful installs consumed 3,134s (median 186s, p95 225s) against
  a median 206s for the whole security job. Released quickstart installs
  cargo-binstall separately. A fresh demo builder and each journey install
  SDK, federation and Travel MCP dependencies. All five journeys prepare
  Chromium and the model server before checking prior journey receipts.
  Demo publication installs SDK and Chromium again. Mobile jobs build
  consumers per platform. Preserve clean installation tests and validate
  cached contents before running tools.

## Cache observations

Within the latest cohort, 97 successful executed jobs matched explicit
restore step names. There were **97 restored-key messages and 40
missing-key messages** across those jobs. That is 70.8% restored among
137 classified messages. A restore can use a fallback. Nine additional
generic restore confirmations came from a multi-cache mobile job and
have no corresponding restored-key message. Exclude those from the ratio.
Step time includes download, extraction and action overhead.

| Job family | Jobs | Restored | Missing | Median restore s/job | p95 |
|---|---:|---:|---:|---:|---:|
| Model SDK | 36 | 23 | 13 | 13 | 72 |
| Native installer | 47 | 61 | 19 | 21 | 89 |
| Demo build | 2 | 3 | 3 | 41 | 76 |
| Demo qualification | 6 | 6 | 0 | 42 | 211 |
| Catalogue | 4 | 1 | 3 | 0 | 14 |
| Mobile fixtures | 1 | 1 | 1 | 40 | 40 |
| Mobile render | 1 | 2 | 1 | 28 | 28 |

Restore steps took 3,119 job seconds in aggregate. The repository cache
usage endpoint showed 15 entries totalling 10,621,197,622 bytes at
collection. Storage churn and eviction causes require time series.
For Model SDK, single-restore executions had median/p95 **106/230s**
versus **427/791s** on a miss. Even within ubuntu-24.04 medians were
58s (4 restores) and 228s (2 misses). The commits and runner conditions
differ. This observational sample excludes failures and silent cache
clients. It cannot establish causal speedup or compiler hit rate.

## First prospective measurement

After the snapshot, the initial report-only revision
[041f207](https://github.com/profitgrowinginnovator/fastgentic/commit/041f2074cedcc7d05e9fde49744740e5ebe22750fb110d2f6745ec8ba7d11a36)
added Markdown, TSV and a jq replay under docs. Both required workflows
started at 10:02:14 UTC on 22 Dec. [SDK](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51028975259)
finished in 55s. [Quality and security](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/51028975245)
finished in 894s. This mixed evidence change exceeded two minutes.
Use a separate pure Markdown fixture when evaluating narrower routing.
These observations are outside the frozen cohort.

## Migration and acceptance measurements

Measure the same SHA, impact, gate set and runner architecture before and
after. Record first useful result separately from all required checks,
full qualification and wall time including retries. Keep failures, skips
and missing assignments visible. Preserve the old path until independent
review and parallel runs demonstrate equivalent coverage and fail-closed
behaviour. Revert routing to the current path on any mismatch. Never
restore untrusted outputs into a privileged build.

| Next PR | First experiment and validation gate |
|---|---|
| 02 | Shadow the existing planner on docs, frontend, one Rust leaf, SDK, WASM runtime, demo and infrastructure diffs. Compare reverse dependencies, renames, deletions, mixed changes, unknown inputs and security-sensitive edits against full checks. Keep existing required contexts during parity review. |
| 03 | First measure verified cargo-audit installs and model cache stability, then compare sccache and Cargo outputs on paired cold and warm builds. Record transfer, hit type, compile time and byte equality. Verify all reused tools, models and common WASM with separate trust namespaces. |
| 04 | Profile Rust CodeQL analysis and compatible nextest suites. Compare selected tests and findings to full runs, including ignored and serial cases. Keep mandatory security coverage and native regression gates. |
| 05 | Check capacity before expensive dependencies. Reuse the isolated preflight and single-use provisioner only for trusted release revisions. Bound infrastructure retries, distinguish cancellations and refuse inadequate hosts. |
| 06 | Split native, engines, signed apps and workers, demos and website, SDK and cloud identities. Track cross-input invalidation and promote only exact verified bytes with signed receipts. |
| 07 | Serialize explicit release intent. Check versions, registry rights and runner health first. Rehearse resumable stage failure and concurrent requests without publishing. Never retry deterministic product errors. |
| 08 | On an authorized target measure immutable staging, health, app smoke tests, data and configuration compatibility, controlled promotion and rollback. Retain the last known-good version. |

| Target | Before | After evidence required |
|---|---|---|
| Docs <120s, frontend <180s, warm small Rust <480s | Mixed green required workflows p95 1,005s. No isolated change-class baseline. | Replay each class on both paths, measure end to end and report skipped checks with reasons. |
| Queue p95 <180s | 113s recent overall, 209s main publication history. Several pools miss. | Report per pool alongside acquisition failure rate. |
| Warm full release <3,600s, success >95% | Two actual successes in 6,340s and 8,574s. Warm status unverified. | Count distinct explicit release intents across a representative period including blocked attempts. Split cold and warm with runner availability recorded. |
| Staging <600s, compatible rollback <300s | No staging or rollback timings in the Actions sample. | Time deployment to healthy service and rollback to restored service with compatible data. |

All after measurements remain open. This baseline does not demonstrate
any replacement pipeline, staging operation or product acceptance.
