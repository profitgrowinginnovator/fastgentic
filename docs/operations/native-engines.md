# Refreshing native release engines

1. Review the engine changes and commit the complete source, toolchain
   and dependency lock. Put the full commit ID in
   `scripts/binstall/engine-source` and both literal source references in
   `.github/workflows/qualify-engines.yml`. Keep both Windows source checks
   current through independent review.
2. Run **Qualify native engines** on GitHub. Check the repository, workflow,
   checkout commit, successful completion of all six native jobs and the
   absence of unreviewed workflow changes. Use one completed run. The
   workflow requests 90 days of retention, subject to repository limits.
3. In a clean checkout with the pinned commit available, download to a new
   directory, generate the proposed inventory and review the diff.

```sh
stage=$(mktemp -d)
gh run view "$RUN_ID"
gh run download "$RUN_ID" --pattern 'native-engines-*' --dir "$stage"
cargo run --locked -p fastgentic-distribution -- propose-engine-pins "$RUN_ID" "$stage" > "$stage/pins.json"
git diff --no-index scripts/binstall/engine-pins.json "$stage/pins.json"
```

4. After verifying the candidate, copy the reviewed inventory to
   `scripts/binstall/engine-pins.json`. Commit it for review. Run
   `cargo run --locked -p fastgentic-distribution -- check-sources` and
   the distribution test suite. Check the release run downloads the
   reviewed artifacts and its engine receipts match the inventory.
5. Require all platform and application gates before publication. Never
   substitute binaries from a previous version or refresh pins in the
   signing job. If the artifacts expire, repeat qualification and review.

## What runs before and after merge

Code PRs keep the required Rust and CLI, SDK and security checks.
[Documentation-only changes](ci-impact.md) use static checks and a credential scan. New
commits cancel superseded PR checks. For relevant non-draft PRs, Publish
Fastgentic validates source and engine pins and selects Windows ownership
and Linux ingress checks from the merge diff. Unknown inputs select both.
To rehearse all installers before merge, run
`gh workflow run publish-main.yml --ref "$DEVELOPMENT_BRANCH"` on a
development branch with an unpublished version.

Release pushes to main qualify all six installers using the current run's
ingress artifact. PR binaries never enter publication. Security still runs
on main. Rust and CLI tests can be skipped on main only for a two-parent
merge of a same-repository PR with successful checks and a matching Git
tree recorded by that PR's quality workflow. Only artifact metadata is
read. A changed tree, missing or expired marker (seven days), unavailable
API, squash or direct push runs the tests again. Scheduled checks still run.

## Retrying a release check

For a transient failure, open the run summary and choose **Re-run failed
jobs** or copy the command for a single failed job. Use one of these:

```sh
gh run rerun "$RUN_ID" --failed
gh run rerun --job "$JOB_ID"
```

GitHub uses the original commit and reruns dependent jobs. Successful
independent jobs stay complete. Check publication and external effects
before retrying. Provision a fresh single-use runner for isolated jobs.
If an input artifact has expired, rerun its producer and dependents.
After a code fix, push a new commit. Rerunning the old job cannot pick
up the fix.

Independent engine builds run on changes to their checkout pin or
workflow on development branches. Packaging updates consume the reviewed
inventory without recompiling these engines. Other required workflows
retain their own triggers and merge checks.

### Installer catalogue

The installer workflow builds the flow, record, worker, knowledge and parallel components
once per installer run, in parallel with Linux ingress. The Ubuntu x86_64 job
verifies the pinned P3 tools, compiles locked source and strips the components.
Each native packaging job downloads that run's catalogue and checks the
SHA-256 inventory against the separate job output. The signed seed supplies
the native tools and local infrastructure adapter. SQLite, the router and
the record validator come from the same source build as the components.
Install the verified sqlite-provider.wasm as sqlite.wasm outside the extension
registry. The installed service check runs both invoice templates and verifies
that pending independent review and a single supplier seed survive restart. The catalogue carries no private records, model
weights or provider credentials.

For a maintainer rehearsal on Ubuntu x86_64 or Apple Silicon, use a clean checkout with
the qualified engine inventory. After provisioning the pinned P3 tools, run
`fastgentic-distribution installer-catalogue` from the repository root.
Retain the last output line as `FASTGENTIC_CATALOGUE_SHA256` and transfer
`target/installer-catalogue` to the same path on the native build machine.
Use the normal native build procedure with that variable set. Missing,
additional or changed catalogue files stop packaging. Keep the digest
independent of the transferred directory.

The ordinary installer check exercises the packaged host. The watch check
also builds the worker and knowledge templates and tests an edit and rollback.
The operator must still arrange authorized model and knowledge services to
run those integrations.

## When GitHub cannot provide Apple Silicon

Check the job annotation, runner name and step list. If GitHub never assigned a runner, the ARM job produced no output. A cancelled job in an active matrix can only be retried after the run ends. Check for successful artifacts before retrying. An old run keeps its original workflow.

On a reviewed `release/` branch with the fallback workflow, set the repository variable `FASTGENTIC_ENGINE_ARM_RUN` to `RUN_ID/NEXT_ATTEMPT` and retry only the cancelled Apple Silicon job. Remove the variable after scheduling. This keeps the other five results in the same run. For a fresh six-platform run, dispatch **Qualify native engines** on that release branch with **isolated_arm** selected. The dispatch option applies only to attempt one.

Use a trusted isolated Apple Silicon Mac with at least 16 GiB, no signing or production credentials and a separate approval for this job. Verify the pinned engine commit, workflow, current release branch tip, run ID and actual attempt. Build the distribution tool from that reviewed revision. Check admission before registering.

```sh
target/debug/fastgentic-distribution run-isolated-mac-engines "$RUN_ID" "$HEAD_SHA" --attempt "$ATTEMPT" --check-only
target/debug/fastgentic-distribution run-isolated-mac-engines "$RUN_ID" "$HEAD_SHA" --attempt "$ATTEMPT"
```

The temporary runner accepts one job with a unique run and attempt label. Verify its removal and the GitHub job identity after execution. The same native checkout, host check, locked build, executable tests and artifact upload apply. The workflow cannot sign a release. Never combine engine pairs from different runs. A failed or interrupted registration requires checking the runner and artifact state before another attempt.
