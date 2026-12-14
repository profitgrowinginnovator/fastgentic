# RD-1 qualification record

The candidate is on `symphony/RD-1`, based on
`0e347502ded5e424c0468114de84b31a682a4cba8de7b606b3ac90991647b0f7`.
The brief's SHA-256 is
`67987e346acaa3eee7ee6bf4bda931cdf11faf548b6e741a83070f72dfd9177c`.
The exact reviewed and accepted head was `a2b92c0155fee65743f868e2457db32b9922588d03255e6b0a6a2cbf61f75cab`.
[PR #61](https://github.com/profitgrowinginnovator/fastgentic/pull/61) landed on protected main as `a620c8ae8955beb52490a214a2eec6eb8835073a70f391e2e97ab84420c2a825`.

## Constitution and compatibility

- The root constitution, vision and catalogue define the standard JSON-only
  business app, the shared renderer and the reusable extension boundary.
  There are no tracked nested constitutions at this candidate. The CI check
  requires any future nested constitution to link directly to the root.
- [ADR 0035](../adr/0035-constitution-and-declarative-migration.md) records the
  five abstractions, the logical gateway, signed artifact lifecycle, allowed
  extensions and the owner approval boundary for migration exceptions.
- The [implementation roadmap](../../IMPLEMENTATION.md) preserves the historic
  milestones and links to the redesign dependency graph for current scheduling.
  Its [operations record](../operations/architecture-alignment.md) holds the
  variable verification procedure. The accepted [secrets](pr20-add/addendum-4-acceptance.md)
  and [model workflows](pr20-add/addendum-5-acceptance.md) remain qualified for
  their recorded scenarios and deployment profiles.
- There were zero constitution and link checks in the quality job before RD-1
  and one afterward. Existing security and release steps remain in place.
  Added or deleted runtime, WIT, frontend and deployment files total zero.
  Retirement candidates remain active until their replacements pass the
  documented compatibility, security, recovery and visual gates.

## Local checks

Ran on Apple Silicon macOS on 14 December 2026 with Node 20.11.0, Rust and Cargo
1.97.0, Python 3.11.5 for the retained boundary check, Gitleaks 8.30.1 and
cargo-audit 0.22.2.

| Command | Outcome |
| --- | --- |
| `git diff --check` | Exit 0. |
| `node --check scripts/orchestration/check-constitution.mjs` | Exit 0. |
| `node scripts/orchestration/check-constitution.mjs` | Exit 0 across 13 documents. Disposable fixtures returned exit 1 for a missing file, missing section and missing nested root link, then exit 0 after restoring the valid links. |
| `yq` check of the added `jobs.quality.steps` entry | Exit 0. Confirmed that the existing quality job invokes the validator. |
| `cargo fmt --all --check` | Exit 0. |
| `cargo test --locked --offline -p fastgentic-contracts` | Exit 0. Two tests passed. The doc-test harness contained zero tests. |
| `cargo clippy --locked --offline -p fastgentic-contracts --all-targets -- -D warnings` | Exit 0. |
| `P3_DEV_ROOT="$validation_root" python3 scripts/check-native-boundary.py` | The worker's first attempt could not locate the pinned toolchain in the qualification directory. An isolated qualification root that referenced the installed `nightly-2026-12-05-aarch64-apple-darwin` resolved it. Exit 0, with 170 kernel packages and 171 host packages matching their inventories and all vendored WIT copies matching. |
| `gitleaks git --no-banner --log-opts=HEAD --redact=100 .` | Exit 0 on the base history. The controller repeats the scan on the candidate commit. |
| `cargo audit --no-fetch --stale --file Cargo.lock` | Exit 0 with advisory DB `9af89d8d` from 11 December. The cached audit reported the existing unmaintained chrono and three yanked serde-family warnings. The first sandboxed run could not lock the Cargo index. The repeat had index access. |

The preliminary architecture review found missing CI checks, contradictions
about presentation and the historical roadmap, and overbroad wording about
unqualified PR-20 work. The candidate addresses those findings. Independent architecture and security reviews passed on the initial candidate.
The final revision added a root Cargo manifest filter to automatic publication,
and the same reviewers verified that exact revision. No new runtime or UI behavior is claimed. The full signed
application, deployment, SDK and browser suites were not run for this change.

## Hosted acceptance

- Rust and CLI quality and Security audit passed on the approved head. [Quality and security workflow](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49294888831).
- SDK quality passed. [Embedded SDK workflow](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49294888801).
- Rust CodeQL uploaded PR analysis 2393610489 with no analysis error. The aggregate reported no new alerts. [Rust analysis](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49294876775/job/151671502044), [aggregate check](https://github.com/profitgrowinginnovator/fastgentic/runs/151671819827).
- The draft publication workflow passed its version preflight and skipped the downstream publication jobs. [Draft publication workflow](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/49294889096).
