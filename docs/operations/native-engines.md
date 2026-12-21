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

Every PR keeps the required Rust and CLI, SDK and security checks. New
commits cancel superseded PR checks. For relevant non-draft PRs, Publish
Fastgentic validates source and engine pins and selects Windows ownership
and Linux ingress checks from the merge diff. Unknown inputs select both.
To rehearse all installers before merge, run
`gh workflow run publish-main.yml --ref "$DEVELOPMENT_BRANCH"` on a
development branch with an unpublished version.

Release pushes to main qualify all six installers using the current run's
ingress artifact. PR binaries never enter publication. Security still runs
on main. Rust and CLI quality, public CLI acceptance and native model SDK
can reuse results independently. Each requires a two-parent merge of a
same-repository PR, its latest PR run within 24 hours, every expected job
successful and a matching Git tree recorded by that workflow. The model
suite includes all six native targets and the worker protocols. Only
metadata is read. The seven-day marker retention supports inspection.

A changed tree, missing or expired marker, stale result, unavailable API,
squash or direct push runs the affected tests again. Scheduled and manual
checks still run. Public CLI acceptance normally runs first on main because
its PR trigger covers workflow changes. Security audits use current data,
and GitHub maintains CodeQL results separately for the default branch.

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

## Early feedback and website retries

Run `python3 scripts/pr13/documentation.py --source-only` before building to
check documentation links, the install command, demo pairs and JSON excerpts.
The full installed CLI walkthrough still runs during public acceptance.

The macOS builder uploads the qualification tool separately from public
packages. Each native demo job downloads only this workflow run's tool,
checks its SHA-256 against the builder job output before making it executable,
then recomputes the checkout fingerprints and checks the prepared inputs.
No PR executable is promoted to main. The tool contains no qualification
receipt. Each demo still needs its own valid receipt or a real journey.

Retry a transient failure from the failed job. If the tool is missing,
expired or the digest differs, investigate the run and rerun the builder and
its dependents after resolving the cause. Never substitute another run's tool.
