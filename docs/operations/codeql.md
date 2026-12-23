# Rust CodeQL on hosted Linux

The repository must have one active CodeQL uploader. GitHub default setup
owns results until the switch below. The advanced workflow keeps the default
suite for Actions, JavaScript/TypeScript, Python, Ruby and Rust. It runs on
pull requests into main, merge groups, main pushes, weekly and on demand.
Only obsolete runs on the same pull request are cancelled. The release
checks for a successful `/language:rust` upload for the exact main commit.

## What is reused

Rust analysis uses the CodeQL extractor's Cargo target directory under
the temporary runner directory. Cargo registry downloads, the index and
public Git dependencies share a separate cache. A change to manifests or
lockfiles allows restoring older downloads so Cargo can fetch the delta.
Build output requires matching compiler, runner family, architecture,
manifests, lockfiles, toolchain, Cargo settings, build scripts and workflow.
Cargo checks freshness after restore. Never share these targets with
release, signing or ordinary compilation jobs. Only successful protected
main scans populate these caches. Pull requests can restore them.

Keep the scan independent of caches. Every revision goes through extraction,
database finalization and query evaluation. Never restore SARIF, query
results, credentials or a whole home directory. Check the Actions summary
for both hits and the extractor log for `cargo_target_dir: Some`. A cold
run is expected on the first main scan or after eviction. Compare total
job time, input count, loaded queries and extraction diagnostics across
identical revisions before attributing a speedup to a cache.

## Switching uploaders

1. Land the reviewed workflow while default setup is active and
   `FASTGENTIC_CODEQL_ADVANCED` is unset. Confirm the ruleset requires
   CodeQL and the five existing analyses completed for main. Keep main
   unchanged during the switch and wait for any release to finish.
2. Set the Actions repository variable `FASTGENTIC_CODEQL_ADVANCED` to
   `true`, switch off default setup, and immediately dispatch
   `codeql.yml` on main. GitHub rejects custom CodeQL uploads while
   default setup is enabled. Leave the CodeQL ruleset in force.
3. Check the new analysis key and all five categories on the exact SHA.
   Re-run on the same SHA to check both cache hits. Check the next PR
   against main and verify the required scan. Keep the previous results
   for comparison. Never substitute a trial job for a security result.
4. If uploads or coverage regress, restore GitHub default setup with
   the same five languages, default suite, remote threat model and weekly
   scans. Unset the variable and verify the new main and PR analyses
   before resuming releases.
