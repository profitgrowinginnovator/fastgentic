# RD-0 evidence: preflight, not acceptance

Date: 2026-12-14. Status: **installed and smoke-tested. Vendor task qualification pending.** The brief remains in `prs/`.

## Observed environment

- Apple Silicon macOS, 16 GiB physical RAM; 128 GiB free at initial inspection.
- Codex CLI 0.145.0, logged in using the existing ChatGPT account. No credentials
  read, copied into worktrees or included in this record.
- Git 2.41.0, SHA-256 Git object format in retained Fastgentic history.
- Primary workspace: unborn `master`, source untracked, current owner policy
  pack and unrelated release edits. Preserved without changing its Git metadata.
- Persistent engineering checkout restored from the retained verified bundle,
  fetched `origin/main`, and branched `feature/rd0-orchestration` at
  `4a8bbe4154b85b8ac21db18169b78105c679ed65388bfa4fabf81f9208726ef0`.
- GitHub main is protected. No open issues or PRs were listed at inspection.
  Local gh identity is the repository owner; connected GitHub app is read-only.
- ARM Homebrew installed Orchestrator.inc 0.16.0 after owner approval. The\n  daemon passed the isolated lifecycle smoke test recorded below.

## Executed work and results

1. Read the owner mission attachment, all 17 RD briefs and current constitution,
   vision, architecture, contracts, human-work, implementation, design,
   catalogue, security, workflow and orchestration documents.
2. Independent read-only architecture reviewer checked admission, authority,
   constitutional drift and all pilot acceptance gates. Independent read-only
   vendor reviewer inspected official source and compatibility/security gaps.
   These reviews are preflight only, not exact-head acceptance of RD-0.
3. Restored/fetched the source checkout; remote main matched the retained release
   base. Copied exactly 23 owner policy/brief files; hashes are in
   `docs/orchestration/owner-pack.json`. Local release-tool changes in the primary
   workspace were neither overwritten nor folded into RD-0.
4. Validated the 17-task seed: unique IDs; all brief hashes match; no missing
   predecessors or dependency cycles; no accepted predecessors; no redesign
   admission. RD-1 is conservatively gated by RD-0 per ORCHESTRATION.
5. Actual baseline test, exit **0**:

   ```sh
   PKG_CONFIG=/opt/homebrew/bin/pkg-config \
   CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 \
   CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
   CARGO_TARGET_DIR=/Users/maarten/Documents/GitHub/fastgentic-redesign/target/rd0-baseline \
   cargo test --locked -p fastgentic-contracts
   ```

   Compilation 8.32 seconds. Two actual integration tests passed:
   `normalize_both_prior_shapes_and_keep_opaque_versions` and
   `versioned_health_readiness_and_strict_shape`. Library/doc tests contain zero
   cases. This is a baseline run by the current agent, not a vendor worker test.
6. The first Homebrew attempt was rejected for lack of explicit system software
   approval. After the owner expressly approved the Homebrew installation, the
   same official cask command completed with exit 0. The installed version was
   0.16.0, build `cee88fa5a95f`. The ARM archive SHA-256 matched Homebrew metadata
   (`3abf949afda44423cc7ec3cbb4a0d94f9cd569a37955ad35984575f3f54ba603`).
   `codesign --verify --deep --strict` and Gatekeeper assessment passed when run
   with access to macOS trust services. The initial workspace sandbox returned
   a verification error. Homebrew temporarily enabled developer mode during
   cask inspection. Its previous disabled setting was restored and verified.
7. The real installed daemon started on `127.0.0.1:43189` with fresh private
   state under `target/rd0-ao-install.CsTKpG`. Remote telemetry and issue intake
   were disabled. `ao status --json` reported `ready`. `ao doctor --json` exited
   0 with zero failing checks, including SQLite, daemon, Codex discovery and
   Codex launch flags. `ao stop --json` and a final `ao status --json` confirmed
   that the process stopped. The smoke test started no project workers and
   demonstrated daemon lifecycle only.

## Open qualification gaps

All 16 vendor pilot cases in RD-0 are **unqualified**: dependency, duplicate
owner, isolation, real vendor implementation, CI repair, independent exact-head
review, visual rejection/correction, architectural rejection, resource cap,
worker recovery, orchestrator recovery, bounded retry, injection resistance,
approval refusal/head invalidation, pause/cancel and owner digest.

AO's default Codex permission mode is unsafe for this scope; explicit sandbox
configuration must be inspected. Current AO Chat source requires Codex >=0.146.0,
while installed Codex is 0.145.0. TUI compatibility, reviewer delivery of trusted
rules, durable DAG/lease admission and pause/approval enforcement remain to be
proved. Symphony's GitHub tracker is not presumed to supply these missing gates.
No mock or native-subagent interaction counts as vendor qualification.

No redesign implementation, source deletion, issue creation, branch push,
protected merge, deployment, release, signing-key access or paid service change
occurred in this preflight. Existing Fastgentic runtime/CI/release gates are
unchanged. New files are tooling/policy preparation, not platform functionality.
Final exact-head review, formatting/security checks, vendor configuration,
screenshots/a11y and real CI results remain required before acceptance.

## Preflight packet review and checks

An independent Extra High architecture reviewer verified all 23 copied owner
files against the primary workspace, all 17 brief hashes and the acyclic
ORCHESTRATION dependency graph. No blocking preflight defect was found. The
reviewer's wording repair explicitly routes disposable CI failures to the owning
worker; startup guidance now applies to every Codex role and opts out of remote
telemetry before the first daemon launch. This is not vendor or milestone
acceptance and does not supply the final exact-head review.

`cargo fmt --all --check` and `git diff --check` passed with exit 0. Manifest
checks confirmed 17 unique tasks, 16 explicitly unrun pilot cases, and zero
claimed completed tasks. No external CI or security-scan pass is claimed.

## Local pilot preparation

The SDK suite passed all 47 tests using Node 24.18.0. Dependencies came from
`npm ci --prefix sdk --ignore-scripts --no-audit --no-fund`. The existing
`npm test --prefix sdk` entry point built the SDK packages and exited 0.

The [visual fixture](../orchestration/fixtures/visual.mjs) renders the current
Fastgentic timeline through `@json-render/react` 0.23.2 with in-memory synthetic
records. With Chrome 158.0.8127.109 installed, run
`node docs/orchestration/fixtures/visual.mjs` from the repository root. The
script writes captures and measured results under `target/rd0-visual/`. The
[recorded run](rd0-visual/results.json) includes timestamps, captured viewport
sizes, browser and Node versions, and hashes of the fixture, timeline source
and SDK lockfile. The run exited 0.

An independent visual reviewer rejected the [seeded mobile capture](rd0-visual/seeded-defect-mobile.png)
for clipped content and washed-out status labels. It had 170 CSS pixels of
horizontal overflow and a minimum measured timeline text contrast of 1.60:1.
All five corrected captures had zero overflow, including the
[320 px capture](rd0-visual/reflow-light.png), and minimum measured text
contrast of 6.41:1 in light mode and 6.77:1 in dark mode. The reviewer confirmed
that the current step was legible and identified by text. The script also
checks the named region, list length and current-step semantics. Coverage is
limited to selected timeline text, viewport reflow and these semantics. The
vendor review and repair sequence, full accessibility audit and the production
shell remain unqualified. Both fixture variants were rendered in one run.

The installed Codex 0.145.0 macOS sandbox was exercised with disposable marker
files in separate `worker` and `peer` directories. Using
`codex sandbox --permission-profile :workspace -C WORKER -- COMMAND`, the
command created its own marker and was denied a write in the peer directory.
Using `codex sandbox --permission-profile :read-only -C WORKER -- COMMAND`,
the command read the existing marker and was denied a reviewer write. The
outer assertions verified both denied files were absent. The probe exited 0.
The earlier legacy `-c sandbox_mode=...` invocation exited 2 because this
sandbox subcommand requires an explicit permission profile. These observations
cover local marker writes only. The vendor must still demonstrate its effective
worker and reviewer permissions with actual tasks. See the
[Codex permission profiles](https://learn.chatgpt.com/docs/permissions).
