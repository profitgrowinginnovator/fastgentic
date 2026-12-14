# RD-2 qualification record

## Admission and scope

- Brief: `prs/PR-RD-2.md`, SHA-256 `02b00032239c52f5ffec95cc959e4e4e3841dcea937d8c32790bb907b16df894`.
- Dependency: RD-1 accepted on `a2b92c0155fee65743f868e2457db32b9922588d03255e6b0a6a2cbf61f75cab`.
- Worker base: `10f8147` (`symphony/RD-2` at admission).
- Approved write scope: `scripts/inventory`, `docs/inventory`, `docs/evidence/PR-RD-2.md`.
- This milestone makes no runtime, ABI, dependency, deployment, UI, or source-deletion change.

## Implementation

`scripts/inventory/main.rs` is a standalone, dependency-free Rust inventory tool. It reads `git ls-files -z`, records bytes, text LOC, language, purpose and migration classification for every tracked file, and emits a deterministic JSON document bound to the checked-out commit. Before reading files it rejects staged or unstaged tracked changes, so the recorded commit cannot be paired with a different worktree snapshot; untracked output files remain allowed. Classification is based on transparent repository path shape; it does not encode application IDs, roles, schemas, ports, routes, or business outcomes.

`docs/inventory/migration-ledger.json` records the owner and exit criterion for each migration family. The generated inventory lists the complete set of tracked `examples/*` variants, including fixtures and qualification paths, so undocumented example variants are detectable by diffing the committed output after regeneration. Historical evidence and signed artifacts remain explicitly retained. No source or data was deleted.

`docs/inventory/path-observations.json` records the observed prepared/source launch families, duplicate runners, direct example-owned record access, protocol-specific adapters, role/workspace processes, fixture assumptions, the empty nested-constitution check, and the deliberately unmeasured orphan-asset question with evidence paths and follow-up criteria.

## Reproduction and baseline

Commands are run from the repository root. The tool writes only inside the checkout.

```sh
mkdir -p target/tmp
rustc --edition=2024 --test scripts/inventory/main.rs -o target/tmp/rd2-inventory-tests
target/tmp/rd2-inventory-tests
rustc --edition=2024 -D warnings scripts/inventory/main.rs -o target/tmp/rd2-inventory
target/tmp/rd2-inventory --root . --output docs/inventory/repository.json
```

The inventory command must run with a clean tracked worktree. It fails closed
if staged or unstaged tracked content is present, while allowing the untracked
inventory output used during baseline generation.

The committed `repository.json` is generated against the admission base `10f8147c9905b5f4e00e78106f9c5268d21500187ead07f5df4b5ece2a69d7ce`, before the new untracked evidence files enter the tracked set. It contains the reproducible source baseline: 2,901 tracked files, 27,523,707 bytes, 312,776 text lines, 112 binary files, six classification totals, language totals, every tracked path, and coverage for 534 tracked example files across 16 example variants (including root-level example assets). `root` is normalized to `.` so the JSON remains portable across worktrees. After the controller records the candidate commit, regenerate the inventory against that exact accepted base if a post-commit inventory is required; the baseline facts above intentionally describe the pre-change repository.

| Migration purpose | Files | Bytes | Text LOC |
| --- | ---: | ---: | ---: |
| Keep | 1,786 | 21,763,648 | 155,065 |
| Genericise | 350 | 2,397,779 | 67,031 |
| Replace with JSON | 102 | 332,225 | 12,793 |
| Test-only | 331 | 1,889,647 | 51,843 |
| Delete after parity | 288 | 973,724 | 22,124 |
| Justified exception | 44 | 166,684 | 3,920 |

Environment for this run: macOS Apple Silicon worker, Rust/Cargo 1.97.0, Node 20.11.0, Python 3.14.6, Gitleaks 8.30.1. The standalone inventory unit suite passed 3/3; `rustfmt --check` and `rustc --edition=2024 -D warnings` passed. Repository `cargo fmt --all --check`, `cargo test --locked --offline -p fastgentic-contracts` (2 tests), `cargo clippy --locked --offline -p fastgentic-contracts --all-targets -- -D warnings`, constitution/link validation, JSON validation, and `git diff --check` passed. Gitleaks scanned the 327-commit base history and found no leaks. `cargo-audit` was not installed in this worker and was not run; the existing RD-1 record contains the last accepted audit result.

The following values are intentionally not fabricated. RD-2 does not have one generic invocation workload or one persistent runtime path to measure across all historical demos; the current process topology is demo-specific and some paths require external model/browser services. Cold start, latency percentiles, RSS, and artifact size therefore remain `unmeasured` until PR-21/PR-22 define representative workloads and controlled runners. Operator commands and launch paths are enumerated by the tracked file inventory, `path-observations.json`, and existing demo documentation; process and memory measurements must be attached to the relevant real journey rather than inferred from source counts.

## Classification and retirement map

| Family | Current decision | Planned replacement | Owner / exit condition |
| --- | --- | --- | --- |
| `examples/**` application runners, JSX, relays, SQL and native helpers | Delete after parity | Signed JSON application, shared JSON-render catalogue, persistent gateway and registered capabilities | RD-8/RD-9/RD-12–RD-16; parity, authorization, recovery and visual evidence |
| `examples/**` JSON definitions and knowledge/fixture data | Replace with JSON or external stores | Canonical application JSON plus external records, files and indexes | RD-3/RD-5/RD-12–RD-16; schema, migration, boundary and recovery evidence |
| `examples/**` checks and protocol/security/recovery fixtures | Test-only | Generic conformance, security, recovery and browser suites | RD-8/RD-9/RD-12–RD-16; equivalent accepted evidence |
| `examples/infrastructure/**` | Genericise | Registered provider and adapter catalogue | RD-3–RD-6; provider swap, signature, egress and isolation gates |
| `sdk/**` | Genericise and retain | Shared webchat, catalogue, React/React Native and protocol clients | RD-7–RD-10; SDK, accessibility, protocol and visual gates |
| `scripts/**` | Justified exception or test-only | Scoped Rust CLI and trusted qualification tooling | RD-11/RD-16; protected-gate equivalence |
| `crates/**`, `components/**`, `src/**`, `wit/**` | Genericise and retain | Five-abstraction platform and registered extension boundary | Platform owner; architecture/security/compatibility/recovery gates |
| `prs/done/**`, `docs/evidence/**` | Keep | Historical evidence and rollback provenance | Repository owner / release operator; retain indefinitely or by policy |

## Security, recovery and compatibility status

RD-2 is an inventory change and introduces no new trust boundary or execution path. Existing security, recovery, signed-release and visual evidence remain the responsibility of the paths recorded in the inventory. No deletion is eligible yet: every candidate carries an explicit parity/security/recovery exit criterion. The inventory tool itself operates on tracked source only and does not read credentials, mutable business data, or external services.

## Known limitations and follow-up

- Runtime latency, cold start, process count, memory/RSS and artifact-size baselines are not claimed here; PR-21 through PR-24 must define and measure real workloads.
- Example behavior remains on the existing qualified paths until the shared JSON-render/runtime replacements pass their acceptance gates.
- The root has no active Git remote in this worker checkout, so active GitHub PR/check state was reconciled from local branch history and the accepted RD-1 evidence; protected review and landing remain controller responsibilities.
- Independent architecture/security review, hosted checks, and owner acceptance are still required for this exact head. This record is not a merge or release claim.

## Independent draft review and repair assignment

The original inventory baseline reproduced byte for byte at admission base
`10f8147` (2,901 paths). The draft remains open for repair.

- The inventory accepts `--root examples` and labels a partial inventory with
  the full repository identity. Require the actual repository root or read
  immutable Git objects for the full tree. Prevent tracked symlinks from
  escaping reads and constrain any file output to the admitted checkout.
- Correct the path classification. In the draft, the live
  `scripts/demos/build.mjs`, the qualified Rig operator executable, and the
  Gemma `latest` manifest were all incorrectly marked test-only. Add focused
  regression coverage.
- Inventory dependency names and versions and add the required variant-level
  scenario, startup, service and executable map. Tie retirement candidates to
  specific parity, authorization and recovery checks. Reuse the historical
  browser captures and benchmark results with their original provenance, and
  identify any baselines that cannot be reproduced locally.
- Keep the original baseline distinct from this repair checkpoint. Report
  checks and remaining blockers for the resulting draft. Run from the assigned
  workspace with temporary output inside its admitted directories. Leave Git
  staging and checkpoint commits to the trusted controller.

This is a local repair assignment, with no acceptance, release, or merge approval.
