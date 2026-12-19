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

## Retrying a release check

For a transient failure on the same commit use
`gh run rerun "$RUN_ID" --failed`. GitHub also schedules dependent jobs.

For a code fix push a new commit. On a same-repository PR update, the
release planner checks the previous head, PR number, base revision,
workflow, job conclusions and changed paths. It can reuse successful
Windows ownership checks, the unexpired Linux ingress artifact, and
successful platform checks whose inputs were unaffected. A new package
recipe invalidates all package checks. Missing history, failed jobs or
uncertain inputs cause fresh checks. The version job logs the previous
run ID and reuse counts. This optimization applies to PR qualification
only. Main and manual release runs always select all platforms.

Independent engine builds run on changes to their checkout pin or
workflow on development branches. Packaging updates consume the reviewed
inventory without recompiling these engines. Other required workflows
retain their own triggers and merge checks.
