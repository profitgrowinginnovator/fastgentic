# Change impact for pull requests

[The baseline](https://github.com/profitgrowinginnovator/fastgentic/pull/88)
showed that the two required workflows took 815s median across 12 green
PR heads. First measure what could safely change. The new **CI impact
(shadow)** job tests selection and publishes a proposal in its GitHub
step summary. It uses a hosted Linux runner, read-only contents access and
no release artifacts, secrets, write permissions or privileged runners.
A new PR revision cancels its superseded analysis.

The package impact report remains advisory. The separate documentation
selector and example dispatch use their own explicit rules. See
[delivery operations](independent-delivery.md) for the resulting workflows.
A Markdown-only change or an update to PNG, JPEG or WebP screenshots under
docs checks links, anchors, README recipes and credentials. Changes to
executable inputs or an invalid comparison keep code checks enabled.
A failed or missing selection fails the Security audit result.

## Run the same analysis

Use a clean checkout of the tested merge commit from the repository root.
Pass the full base SHA from the PR event. For a local feature branch use
the merge base with the intended target. Fetch that base first if needed.

```sh
base=$(git merge-base origin/main HEAD)
manifest=scripts/inventory/Cargo.toml
cargo fmt --manifest-path "$manifest" --all --check
cargo clippy --locked --manifest-path "$manifest" --bin ci-impact -- -D warnings
cargo test --locked --manifest-path "$manifest" --bin ci-impact --test change_impact
cargo run --locked --offline --manifest-path "$manifest" --bin ci-impact -- "$base"
cargo run --locked --offline --manifest-path "$manifest" --bin ci-impact -- --json "$base"
```

The inventory crate remains isolated from the product lock. The JSON
schema version is 1. `direct` records changed workspace packages.
`affected` adds reverse dependencies or all known packages for broad
validation. `include` maps validation families to reasons and `skip`
lists their complement. `full` takes precedence, including when metadata
is unavailable and the package list is empty. `shadow` is always true.
Never interpolate PR-provided package names or report fields into a shell.

## Selection boundaries for the advisory report

The standalone distribution planner and inventory command share
[supplemental checks and diff parsing](../../scripts/distribution/pr_checks.rs).
The standalone entry point still emits only Windows and ingress booleans.
The [impact command](../../scripts/inventory/ci-impact.rs) includes those
requirements and can widen scope. Release qualification, identity checks and
engine pins remain independent of the PR proposal.

* Verify a full ancestor SHA and request a NUL-delimited diff with rename
  detection disabled. Include both old and new paths. Limit the diff to
  1 MiB. Invalid UTF-8, path ambiguity, empty or truncated data, missing
  history and dirty or unreadable worktrees request full analysis.
* Read at most 16 MiB from offline Cargo workspace metadata. Select by
  directory, then traverse local dependency paths in reverse, including
  aliased, optional, build, target and dev dependencies. This deliberately
  over-approximates active features. Ignore registry resolution here.
  Unknown owners, external workspace edges, edited manifests, build files
  and lockfiles require broader checks.
* Contracts and security always stay selected. Markdown can narrow to
  those two families. Executable docs, schema data, authentication,
  engine, workflow and deployment
  boundaries require full validation. A directory called docs can contain
  test fixtures and application inputs.
* The secondary relationships below cover consumers outside Cargo.
  A proposal indicates a need for validation. It never authorizes
  installation, publication, provisioning or deployment.

| Representative input | Expected minimum coverage in addition to contracts and security |
|---|---|
| docs/operations/notes.md | No additional family for this synthetic documentation case |
| sdk/gallery/gallery.css | Frontend, SDK and mobile |
| crates/ingress/src/cloud_job.rs | Rust leaf, ingress, installers and deployment |
| sdk/packages/client/src/index.ts | SDK, frontend, mobile, demos, Rust, WASM, deployment and installer consumers |
| components/router/src/lib.rs | WASM, Rust, signed consumer demos, models, installers, deployment, SDK, mobile and frontend |
| examples/travel/application.json | All families including the compiler, CLI and isolated provider cases |
| deployment/profiles.json | All families |

The local infrastructure component [embeds the shared stylesheet](../../components/infrastructure/local/src/mcp/mod.rs).
SDK packaging also supplies CLI starters. Non-gallery SDK inputs therefore
include the local component, distribution and CLI along with their reverse
dependencies. Example files serve both as application inputs and as
compile-time fixtures for the compiler, CLI, AI component and separately
locked providers. Until those edges can be accounted for across workspaces,
an example edit requests all families.

## Verify routing

Run the selector tests and inspect affected example IDs on a clean commit.

```sh
node --test scripts/orchestration/documentation.test.mjs
node scripts/orchestration/readme.mjs
node scripts/orchestration/check-constitution.mjs --documentation
cargo run --locked --manifest-path scripts/inventory/Cargo.toml --bin ci-impact -- --examples "$base"
```

The documentation selector reads the full merge diff including both sides
of renames. The automatic example dispatcher runs only on main and takes
its IDs from the catalogue. A malformed comparison stops dispatch.
Check the actual job conclusions for mixed, renamed, deleted and shared
inputs before expanding exclusions. Keep required check names stable.
