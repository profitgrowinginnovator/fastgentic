# Reproduce the baseline

From the repository root with jq 1.6, a read-only replay requires no
network access.

```sh
cd docs/evidence/ci-01
jq -nr --rawfile runs runs.tsv --rawfile jobs jobs.tsv -f report.jq
```

The tool validates row widths, unique IDs, run links, expected job counts, complete attempt
coverage, prior execution matches and nonnegative assigned timings.
It prints tab-separated measurements by cohort, event, workflow, runner,
job, unassigned wait, cache signals, selected steps and main run. Job
duration and queue statistics use assigned terminal rows including
interrupted executions. Use the adjacent section headings in the output.
The two time distributions under each workflow cover all closed runs
and then green runs only. All timestamps are UTC. A dash in a TSV field
denotes unavailable or inapplicable data. Zero is measured.

## Collection recipe

GitHub CLI 2.95.0 was used with read access. Compare future samples
against the frozen extracts. A fresh query will have a different window
and reruns can change old conclusions. These commands list the public
metadata needed to repeat collection without retrieving workflow inputs.

```sh
repo=repos/profitgrowinginnovator/fastgentic
fields='.workflow_runs[] | [.id,.path,.event,.head_branch=="main",.head_sha,.run_attempt,.conclusion,.created_at,.updated_at]'
gh api "$repo/actions/runs?per_page=100" --jq "$fields"
gh api --paginate "$repo/actions/workflows/publish-main.yml/runs?branch=main&per_page=100" --jq "$fields"
gh api "$repo/actions/cache/usage" --jq '[.active_caches_count,.active_caches_size_in_bytes]'
```

Union by numeric run ID. Preserve both membership flags, the basename of
the workflow without its YAML extension, main or other branch, full head
SHA and the last attempt number. Record null conclusions as open and count the job rows returned per run. For a
frozen run and job, the corresponding API lookups are as follows.

```sh
run=50895475502
job=157155573580
gh api --paginate "$repo/actions/runs/$run/jobs?filter=all&per_page=100" \
  --jq '.jobs[]|[.run_id,.run_attempt,.id,.name,.created_at,.started_at,.completed_at,.conclusion, (.runner_id!=null and .runner_id!=0)]'
gh api "$repo/check-runs/$job/annotations" --jq '.[]|.annotation_level'
```

* Use job labels matching standard ubuntu, windows and macos pools. Map
  all other labels to isolated and absent labels to a dash. Runner
  assignment uses a nonzero runner ID. A regenerated job on a retry may
  refer to an earlier execution. The replay detects copies before timing.
* Inspect failure annotations privately for explicit hosted non-acquisition
  (capacity), operator cancellation (cancelled) or disconnect (lost).
  An absent annotation code means no supported diagnosis was recorded.
  Inspect failed step names and filtered diagnostics for product, test,
  infrastructure and publication boundaries. Do not copy private cases,
  environment strings, full annotations or raw logs into evidence.
* For each successful step with timestamps, sum completion minus start
  per job. The restore column includes step names beginning with
  `Restore native Rust compilation outputs`, `Restore the signed installer`,
  `Restore compilation work`, `Run actions/cache@`,
  `Run actions/cache/restore@` or `Restore Android`. It excludes post
  steps, saves and artifact downloads. The other three columns match
  `Run cargo install cargo-audit `, `Validate native release orchestration and artifact inspection fixtures`
  and `Perform CodeQL Analysis`. Only the last column for Analyze (rust)
  contributes to the Rust analysis statistic.
* For successful, assigned, non-copy jobs in the latest cohort with a
  restore step, stream job logs through a counter. Count restored keys,
  explicit misses and generic confirmations separately. Keys are discarded.
  Do not count the initial cache-hit announcement as another restore.
  Blank observations must stay missing if logs have expired.

```sh
set -o pipefail
job=157521837257
gh api "$repo/actions/jobs/$job/logs" | LC_ALL=C awk '
  { line=tolower($0) }
  line ~ /^[-t0-9:.z]+ cache restored from key:/ { restored++ }
  line ~ /^[-t0-9:.z]+ cache not found for input keys:/ { miss++ }
  line ~ /^[-t0-9:.z]+ cache restored successfully/ { ok++ }
  END {print restored+0, miss+0, ok+0}'
```

Cache selection used the action and restore name patterns above. These
counters cannot distinguish exact from fallback keys. Check the current
workflow YAML when mapping step names to operations.

## Local checks on the report branch

Rust and Cargo 1.97.0, Node 20.11.0 for the constitution and 24.18.0
for SDK checks. Existing planner and published-source suites passed
three tests each. Inventory passed five unit and two isolation tests.
The two cache and four security-boundary tests passed. SDK passed 74
tests, built examples, packed three clean consumers and bundled both
mobile targets. No release job was dispatched for this report.

```sh
mkdir -p target
cargo fmt --all --check
cargo fmt --manifest-path scripts/inventory/Cargo.toml --all --check
rustc --edition=2024 --test -D warnings scripts/distribution/pr-job-plan.rs -o target/plan-tests
target/plan-tests
rustc --edition=2024 --test -D warnings scripts/distribution/check-published-source.rs -o target/check-source
target/check-source
cargo clippy --offline --locked --manifest-path scripts/inventory/Cargo.toml --all-targets -- -D warnings
cargo test --offline --locked --manifest-path scripts/inventory/Cargo.toml
node scripts/orchestration/check-constitution.mjs
python3 scripts/binstall/test_cache.py -v
python3 scripts/pr13/test_security_boundaries.py
(cd sdk && npm ci --offline --ignore-scripts --no-audit && npm test && node tests/build-examples.mjs && python3 tests/pack.py && node tests/bundle-native.cjs)
git diff --check
```
