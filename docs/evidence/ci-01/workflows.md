# Workflow dependencies at 6178b99

This is the [main workflow directory](../../../.github/workflows).
A job with several predecessors waits for the join. Parallel branches
can therefore change which path controls completion. Observations below
use the [baseline](README.md). Summing medians across jobs would lose
the effect of queues, overlapping jobs, conditions and reruns.

## Development and qualification

| Workflow | Trigger and graph | Critical path and measurements |
|---|---|---|
| quality-security | PR, main push, weekly. Main checks previous → quality. PR and scheduled quality can run with previous skipped. Security runs alongside. | Rust and CLI quality took 786s median, 997s p95. Security audit took 206s and 250s. A verified tree can leave security as the longer path on push. |
| embedded-sdk | Every PR → packages (SDK quality) | One sequential Linux job. Install, test, examples, consumer packaging and mobile bundles took 64s median, 72s p95. |
| hosted-mobile | Selected PR paths or dispatch → preflight → fixtures → render matrix. Render also needs the preflight selection. Draft and preflight-only flows can stop early. | Shared fixture job waited 621s and executed 547s in the one sample. Android ran 920s. iOS expired once and then ran 2,172s. Per-platform concurrency retains active renders. |
| model-sdk | Selected model, toolchain and provider paths on PR or main, or dispatch → six native protocol legs and Linux workers in parallel | Last required leg wins. Intel Mac protocol execution p95 791s, workers 254s. A lost Apple Silicon assignment forced a rerun. |
| public-cli | Own workflow PR, main push or dispatch → quickstart | One Apple Silicon job provisions tools and engines, then tests source CLI, SDK and consumers. Assigned execution median 2,543s. |
| released-quickstart | Selected acceptance or workflow PR, main push or dispatch → released-quickstart | One Linux job installs a signed public version and exercises an empty directory. Execution median 367s. It tests what is public at install time. |
| qualify-engines | Selected non-main pushes or dispatch → six pinned native engine builds | All six needed for the full host/compiler inventory. Intel Mac median execution 819s. Apple Silicon had an assigned queue maximum of 939s and two missed acquisitions. |
| website-qualification | Dispatch → demo-build → demo-qualify | No standalone run in this sample. Uses the same nested workflows as publication. |
| demo-build | Reusable call → build | Fingerprint → validate prior bytes or provision and rebuild → prepared packages. Median execution 1,515s across versions. |
| demo-qualify | Reusable call → house-readiness → five parallel journeys consuming the prepared archive | Readiness calls isolated-ready. Travel, network, explorer and invoice use hosted Apple Silicon. House needs the adequate isolated host and fails explicitly if unavailable. Receipt checks can avoid rerunning an already verified journey. House execution p95 2,760s, explorer queue p95 1,170s. |
| isolated-ready | Reusable call → readiness | Linux checks the status for the commit, run, attempt and role up to 30 times with 10s sleeps. This checks admission, never guarantees prompt assignment. |
| Managed CodeQL | GitHub-managed dynamic analysis → Actions, JS/TS, Python, Ruby and Rust legs | All 19 runs passed. Rust took 1,173s median, 1,590s p95. The analysis step alone took 1,158s median. Other languages’ execution p95 ranged from 50s to 114s. Verify configuration and findings with the repository security owner before changing defaults. |

The [checked-in ruleset](../../../.github/main-ruleset.json) requires
Rust and CLI quality, Security audit and SDK quality with a current base
and an approving review. These are the two workflows used in the paired
green PR calculation. Additional conditional qualification and managed
analysis are tracked separately. Quality compares same-repository merged
tree metadata with successful PR evidence. It does not execute a PR
artifact in a trusted context.

## publish-main

The main push trigger already filters to Cargo.toml and
.github/release-retry. A broad PR path filter reaches version planning
and source validation. The planner only scopes supplemental Windows and
ingress work. Draft and dispatch conditions differ. Installer assembly
requires a non-PR event. An existing immutable release can terminate
after verification. Normal release dependencies follow below.

```mermaid
flowchart TD
  V[version] --> W[windows-grants x2]
  V --> I[linux-ingress]
  V --> B[build x6]
  I --> B
  V --> D[demo-build]
  D --> Q[demo-qualification]
  D --> R[demo-receipts]
  Q --> R
  D --> A[demo-publications]
  Q --> A
  B --> A
  R --> A
  C[Managed Rust CodeQL upload] -.-> A
  E[Reviewed native engine run] -.-> B
  S[Isolated readiness status] -.-> H
  S -.-> Q
  B --> H[production-readiness]
  B --> F[production-fixture]
  H --> F
  F --> T[production-packaging]
  V --> P[preview]
  W --> P
  B --> P
  A --> P
  V --> L[publish]
  W --> L
  B --> L
  T --> L
  A --> L
  V --> X[publication-validation on repair dispatch]
```

Solid arrows represent job dependencies. Dashed arrows represent data
and status checks inside the jobs. The readiness statuses are distinct
for house and production and scoped to the run and attempt.

* Before signing demos, the [Rust CodeQL gate](../../../crates/distribution/src/codeql.rs)
  requires a successful main analysis for the exact commit and category
  `/language:rust`. It checks at 30s intervals with a 20-minute budget.
  Missing or errored results block publication. Preserve this dependency
  even if the public package build is separated from ordinary main CI.
* Each of six installers consumes this run's Linux ingress and reviewed
  native engines. Both Windows grant legs also gate preview and publish.
  Production readiness calls isolated-ready. The single-use production
  host emits a signed fixture for offline Linux packaging.
* Demo build and installer work overlap. All required journeys feed
  receipts. Demo publication consumes those receipts and the installers.
  Preview and publish can run concurrently. Only publish needs production
  packaging. Final publication is restricted to an eligible main push.
  Release concurrency groups use a PR number or run ID. Distinct push
  IDs do not serialize operations on one version.
* Dispatch supports website-only development, an admitted main fixture
  replay through production-packaging, or standalone publication-validation
  from a completed main run. Repair dispatch never counts as publication.
  The failure-only retry-guide joins all diagram jobs except
  production-readiness, which gates the fixture transitively.
* Cross-workflow inputs include reviewed engine run pins, the public
  installer and published registry metadata. Website qualification and
  publication share reusable workflows. Public and released quickstarts
  have independent triggers without an Actions dependency on publish.
  There is no dedicated staging or rollback workflow in this tree.

### Observed release path

[Run 50895475502](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/50895475502)
started 21 Dec at 20:47:16 UTC. In attempt 1 demo build finished at
21:11:53. Intel Mac finished the installer fan-out at 21:14:15. The
production branch finished packaging by 21:33:53. House failed at
21:25:52 and explorer finished at 21:37:25 after a 1,170s wait.
On attempt 2 house completed at 22:04:46, receipts at 22:09:22, and
demo publication hit a rate limit at 22:39:23. On attempt 3 that stage
ran another 1,482s, ending at 23:05:34. Preview finished at 23:07:48.
Publish waited 136s, ran 139s and finished at 23:10:10. Repeated demo
work and scheduling governed this release even though the final publish
job ran for just over two minutes. The Rust CodeQL wait inside
demo-publications took one second on each of attempts 2 and 3. The
analysis had already completed. Its long standalone duration does not
translate directly into release time saved.
