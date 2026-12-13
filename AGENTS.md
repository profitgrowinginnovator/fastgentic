# Codex engineering instructions

Full House Buying qualification needs at least 16 GiB physical RAM. Standard
GitHub-hosted ARM macOS has 7 GB and must not run that full journey. Use the
native one-job website controller with only `fastgentic-house-RUN_ID` and
`--no-default-labels`, exact trusted branch/head/job admission, and a fresh
private runner/home. Never give it `fastgentic-release` or `fastgentic-p3` labels;
the production gate remains separate. Inspect the actual GitHub job conclusion.
Read ARCHITECTURE.md, CONTRACTS.md, HUMAN_WORK.md and IMPLEMENTATION.md before editing. This pack supersedes earlier architecture proposals, not existing code or user data. Inventory repository, branches, tests and existing design; preserve working functionality and unrelated changes. Do not delete legacy code or migrate production data without approval. If existing implementation conflicts, write migration ADR and propose incremental replacement.

Implement one milestone at a time. Start with PR-00 and PR-01. Do not scaffold the entire platform with empty interfaces. Each milestone must deliver executable vertical slice, tests and evidence. Use real WASM components; mocks permitted for isolated tests but never substitute for required integration tests. No fabricated results, no silent P2 fallback, no fake document redlining, no placeholder provider advertised as production ready. Report blockers precisely. No production credentials or paid services required for core tests. Do not commit secrets. Do not deploy externally or merge without approval.

## Rust execution paths

Use Rust for project-owned CLI, deployment, release/install, demo supervision and qualification orchestration. Do not introduce Python scripts, inline Python workflow steps, or Python runtime dependencies for these paths. Do not move Python to another directory and call that a migration. Frontend JavaScript/TypeScript and browser automation may use the browser tooling they require; the native orchestration around them must be Rust.

Replace existing active Python release and qualification runners incrementally with compiled Rust commands, typed errors, bounded subprocesses, cancellation and structured stage results. Compile, lint and exercise each replacement through the real integration path before retiring its predecessor. Preserve historical records and unrelated legacy helpers until their replacements are qualified. Rust does not eliminate runtime failures: investigate model, protocol, timeout and durable-effect errors directly, and never hide an uncertain effect behind a retry or successful test report.

## Delivery bundles and asynchronous CI

Group related milestone instructions into a substantial, coherent functionality bundle on one feature branch and one pull request towards `main`. Implement and verify the milestones incrementally within that bundle; do not create a separate release or tiny pull request for each instruction file or repair. Archive each instruction only after its own acceptance is actually satisfied.

Push concrete, reviewable bundle changes and start CI while continuing the next independent bundle in a separate branch/worktree. Do not spend an hour idle waiting for workflows when authorized implementation, tests or review remain. Monitor running checks asynchronously, incorporate failures into their owning branch, and preserve unrelated work. Keep release-pipeline repairs separate from the next model/configuration/secrets functionality bundle.

Keep a separate Cargo target directory for each worktree. Build maintainer commands from their owning checkout and verify the expected command/version before using them; do not reuse an executable produced from a different checkout merely because its filename matches. A deliberately preserved runner controller must retain its recorded SHA-256 identity.

Reserve at least 10 GiB free disk for an active isolated release runner. Do not run heavy local Rust builds concurrently with website/production qualification when that reserve cannot be maintained. Pause feature compilation first; reclaim only task-owned generated caches after their jobs finish, preserving source, private cases, pinned WASMs, required executables and recorded results. Use non-incremental builds and reduced native debug information for development experiments when needed, recording those flags separately from release qualification.

Make release stages independently resumable. Persist public build artifacts and explicit source/build/test fingerprints so a small validation or publication fix can rerun the affected stage. Reuse a passed result only when its relevant inputs match; rebuild or requalify changed inputs. A cache hit is not a test pass. Keep signature verification, provenance, native dependency/digest checks, real model/WASM tests and production qualification gates intact.

For a final signing/Binstall validation repair, dispatch `publish-main.yml` on the repair branch with `publication_from_run=COMPLETED_MAIN_RUN` and `website_only=true`. This read-only replay requires all six native builds plus public demo and production/packaging success, compares build/qualification fingerprints, downloads the original artifacts and validates both manifests with real Binstall on all six targets. It cannot publish a release or crate and does not replace final-main production gates. Do not rerun the entire pipeline to diagnose this stage. Keep crates.io Trusted Publishing bound to this repository, `publish-main.yml` and the `release` environment; report account-configuration failures separately from passed runtime qualification.

For a Linux production-packaging repair, first dispatch `Publish Fastgentic` on the repair branch with `packaging_from_run` set to a main run whose production fixture passed and `website_only=true` to skip unrelated installer jobs. This replay validates prior immutable artifacts against the candidate packaging code without publishing. Verify the actual replay job conclusion before landing. Stable publication still requires the final main run's own isolated production fixture and packaging gate; never promote a replay as that gate.

Use the dedicated `fastgentic-release` custom label for the isolated ephemeral production runner, alongside its native OS/architecture labels. Do not also give it the legacy `fastgentic-p3` label: older CLI acceptance jobs must not consume the release runner. Admit only the exact current-main production fixture with its verified assets and no competing eligible job; check the actual GitHub result after the one-job runner exits.

## Demo platform support

The prepared website demo target is all six native platforms: macOS, Windows and Ubuntu/GNU Linux, each on Intel/x86-64 and ARM64. CLI installer availability alone does not establish demo support. Build the platform's actual signed demo workers and qualify its browser experience, real WASM/model path, scoped credentials and durable restart/resume before advertising that platform as supported.

Keep README installation support and prepared-demo availability distinct until the full matrix passes. Record exact upstream platform blockers and implement a tested replacement where needed; do not claim support from cross-compilation alone or silently substitute emulation, P2, mocked WASM or fake inference. Use the unified configuration/secrets and named-model-profile work to avoid a demo-specific Ollama setup or mandatory paid model service.

Keep a practical local-to-cloud walkthrough at the end of README.md, using supported native CLI commands and linking the production profile, identity, secrets, network and rollback setup. Distinguish a local demo from a production deployment and report live-cloud qualification limits honestly; documentation work does not authorize creating paid cloud resources.

Use normal protected merges for fully checked bundle heads. Honor explicit standing user authorization for the current task without repeatedly requesting the same approval; these instructions do not grant approval for unrelated future merges or external deployments.

Keep native kernel dependency allowlist and digest checks. No capability-specific branches in kernel or generic compiler. Prefer simple Rust, typed errors, bounded async operations, cancellation, structured logs. Avoid unsafe Rust unless justified and reviewed. Pin dependencies after compatibility tests. Run formatting, clippy, tests, security checks and relevant integration suites; record commands, versions, exit status and skipped tests. Maintain ADRs for deviations. Do not introduce additional core abstractions without owner approval.

When a PR milestone is done, move its instruction file from `prs/` to `prs/done/`. Leave blocked or incomplete milestones in `prs/`.

## Release versioning

For each deployment of new functionality, increment the last numeric component of the public CLI version in the root `Cargo.toml`: `0.3.0` → `0.3.1` → `0.3.2`, and so on. Update the matching `Cargo.lock` entry and versioned installation metadata, including `docs/demos/native-cli.Cargo.toml`. The executable version, GitHub tag/assets and published crate version must agree. Commits alone do not create a new release version; never reuse or move an already published version for different functionality.

Publish each new functionality release to crates.io through the required release qualification gates so `cargo binstall fastgentic` discovers it. A GitHub-only preview is not a crates.io release. If a gate or credential blocks Cargo publication, report that precisely and do not claim the new version is available through crates.io. Preserve release gates rather than bypassing them.

Finish the current `0.3.0` release repair as one delivery bundle. Implement PR-20-add-2, PR-20-add-3, PR-20-add-4 and PR-20-add-5 incrementally as the next unified model/configuration/secrets bundle on its own branch, continuing useful work while release CI runs. Increment the patch version for each deployed functionality bundle, rather than for every milestone file or commit.

The unified PR-20 addenda bundle targets `0.3.1`. Finish and qualify all remaining
addenda before that release, then align the manifest, lockfile, install metadata,
GitHub assets/tag and crates.io publication. Keep completed brief moves visible
in the user's primary workspace as well as the feature checkout; verify that a
local brief has no changed requirements before synchronizing its archive move.
