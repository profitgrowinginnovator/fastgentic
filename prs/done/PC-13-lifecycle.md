# PC-13 — Clean install, compile, sign, deploy and edit

**Depends on:** PC-12, PC-03, PC-04, PC-05, PC-08, PC-10

**Planning status:** Local and installer lifecycle accepted on 22 December 2026 at [b83f070](../../docs/evidence/PR-PC-13.md#local-and-installer-acceptance). Live private deployment is mandatory in [PC-20](../PRs/PC-20-cutover.md#mandatory-private-deployment-exercise).

**Shared gates:** [Delivery contract](../DELIVERY-CONTRACT.md), [technology decisions](../TECHNOLOGY-DECISIONS.md), [migration matrix](../MIGRATION-MATRIX.md). Dependencies require accepted exact-head evidence, not merely merged code.

## Objective

One generic CLI and manifest path from JSON to runnable P3 business applications.

## Inspect and reuse first

Existing fastgentic CLI, compiler/catalogue/signing, release packaging, prepared profiles, watch and deployment docs; RD-11 and RD-15 gaps.

## Implementation scope

- Carry forward PR-25–27. Publish authoritative versioned schemas, a discoverable resource catalogue and a first-run guide. Verify canonical JSON to signed WASM and supported round-trip export with reproducible inputs and diagnostics. Leave prompt-driven authoring to the follow-on programme.
- Unify supported CLI paths for application validate, compile, sign, install/activate, inspect, run, config/secrets, data seed, upgrade, rollback and stop; adapt documented existing commands instead of unnecessary new syntax. Include catalogue providers and qualified Rig adapter in supported release packaging. Separate app JSON/data, host configuration and optional production services; SQLite local default, existing secrets contract with encrypted production values, no plaintext production credentials in artifacts.
- Compile one logical app to signed/versioned WASI P3 component with locked capability graph. Support deterministic canonical input, reproducible digest where toolchain/environment fixed, atomic activation, validation and health. Watch changes with debounced compile/staging, preserve last healthy deployment on failure; old waiters pinned and recoverable, schema/policy compatibility and audit.
- Provide fresh-machine documented install for local and chosen supported cloud profiles, native/distroless host and optional services; no custom per-example orchestration or prepared DB required.

## Acceptance criteria (all applicable mandatory)

The original checklist below is preserved for traceability. See the linked evidence for the actual tested scope, limitations and production gate.

- [ ] On disposable clean host, install released or exact candidate artifact, fetch catalogue/assets, validate/compile/sign/start JSON with one generic documented command sequence and no prebuilt application DB or hand-installed SQL.
- [ ] Change records, flow, agent, human, knowledge, event/policy and UI JSON; verify new digest and no host/frontend rebuild, existing waiting work resumes old definition; invalid update leaves last healthy version.
- [ ] Verify signature rejection, missing capability, config/secret rotation, concurrent deploy protection and rollback without discarding new transaction data. Document native/container deployment, offline dependencies and supported profiles.
- [ ] Artifact hashes, actual source/build provenance, exact P3 toolchain and install output captured; no claim of released version before authorised release.

- [ ] Run applicable shared delivery contract tests and record exact command, revision, real outputs, failed/skipped checks and qualification limitations.
- [ ] Independent exact-head review passes; update dependency and migration ledgers; no unauthorized merge, release, external spend or deployment.

## Migration and retirement

Replace app-specific prepared profile, launch scripts and bespoke build/deploy glue as migrated; compatibility command aliases allowed only with exit plan.

## Required outputs

- Working changes and tests in the mapped repository workstream; updated contract/catalogue/docs and migration ledger as applicable.
- `docs/evidence/PR-PC-13.md` (or mapped RD evidence) with reproducible commands, artifact hashes, actual results and reviewer decision.
- Explicit remaining gaps, risk, rollback and eligibility of downstream briefs. No placeholder implementation or claim of acceptance where qualification remains open.
