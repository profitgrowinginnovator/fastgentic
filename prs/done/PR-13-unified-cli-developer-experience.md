# PR-13 — Unified CLI, developer experience and documentation

Status: open. Local implementation and test results are recorded in [PR-13 evidence](../../docs/evidence/PR-13.md). The live Cloud Run gate is pending. Depends on PR-00–PR-12 acceptance. This PR supplements the v4 architecture; it does not supersede its contracts. Do not mark earlier incomplete milestones as passed.

## Objective

Ship one public executable, `fastgentic`, that takes a developer from a clean installation to authoring JSON, compiling signed WASM, testing locally, packaging, deploying to Google Cloud Run, inspecting operations and exporting canonical JSON. Internal host/compiler/probe binaries are implementation details, not required user commands.

## 1. Inventory and design gate

Inspect the actual Cargo workspace, binary targets, existing CLI, compiler and host APIs, signing/trust setup, infrastructure profiles, deployment tools, reference applications and PR evidence. Map each proposed command to real functionality. Replace the Hello World entrypoint. Record gaps and any necessary compatibility decisions. Reuse existing implementation; do not create a second compiler, runtime or deployment engine. Preserve existing frozen host/compiler contracts and qualified binaries where applicable; if linking changes a qualified artefact, explicitly document and requalify it. No capability-specific logic in the native kernel.

## 2. Public CLI contract

Use a consistent Rust CLI (prefer existing parser or clap), typed arguments, useful help, predictable exit codes, stdout for results and stderr for diagnostics. Provide `--json` for machine-readable results where meaningful, `--verbose`, `--quiet`, `--version`, shell completions, and noninteractive operation. No panics on user input. Commands below are the intended UX; reconcile exact options with existing contracts and document any deviations.

| Command | Required behaviour |
|---|---|
| `fastgentic init hello` | Create a runnable minimal JSON application, local profile and tests; never overwrite existing files silently. |
| `fastgentic validate application.json` | Validate schemas, references, capability dependencies and permissions; actionable path-specific errors. |
| `fastgentic build application.json -o application.wasm` | Compile and compose a real WASI P3 application; resolve locked dependencies; sign using configured development or production signer. |
| `fastgentic build infrastructure.json -o infrastructure.wasm` | Build the signed WAC-composed infrastructure profile using the same public CLI. |
| `fastgentic inspect application.wasm` | Show manifest, digest, exports, dependencies, resource requirements and signature verification status. |
| `fastgentic export application.wasm -o exported.json` | Recover canonical JSON byte-for-byte; verify round-trip. |
| `fastgentic run application.wasm --profile local` | Run the actual host locally with configured infrastructure; print endpoint and available capabilities; graceful shutdown. |
| `fastgentic invoke invoice.submit --input invoice.json` | Invoke a capability on the selected running environment with authenticated context. |
| `fastgentic test application.json` | Build as needed and run declared deterministic, integration and agent evaluation tests; meaningful nonzero failure status. |
| `fastgentic package application.wasm --target oci` | Produce a runnable minimal OCI image or documented build context, including required signed artefacts. |
| `fastgentic deploy application.wasm --target gcp --project PROJECT --region REGION --service SERVICE` | Validate production profile, package, publish and deploy to Cloud Run; report revision and endpoint. |
| `fastgentic status --target gcp --service SERVICE` | Report actual deployment readiness and revision, not guessed status. |
| `fastgentic logs --target gcp --service SERVICE` | Retrieve authorised deployment logs with appropriate redaction. |
| `fastgentic rollback --target gcp --service SERVICE --revision REVISION` | Explicitly restore a compatible revision; check state/schema compatibility. |
| `fastgentic doctor` | Check toolchain, local profile, credentials availability and deployment prerequisites without printing secrets. |

Provide `fastgentic help` and command-specific help with copyable examples. Consider `dev` as a convenience alias for build/run only if it reuses existing commands. Support explicit environment selection and configuration precedence: CLI flags > environment > project configuration > documented defaults. Never silently select production or fall back to SQLite/local providers in production.

## 3. One public executable, preserve architecture

Expose compiler and host orchestration through reusable Rust libraries or a packaged internal implementation. Prefer one public executable with internal subcommands/library entrypoints. The production container may invoke the same executable in a restricted serve mode or retain the qualified minimal host as a private runtime artefact; document the decision and preserve the trusted kernel boundary. Do not force compiler/deployment dependencies into the production host. A single public CLI is not a requirement to merge all trust domains into one process. No reliance on sibling executables in PATH for normal local build/run/test; any external cloud tooling or build tool prerequisites must be explicit and checked. Keep feasibility binaries out of release distributions. Cargo workspace may retain private binaries for tests and qualification. Publish an explicit release artefact inventory.

## 4. Local first-run experience

Provide a zero-cloud-account quickstart with a deterministic example and local infrastructure. A clean user should not need an LLM key, Docker, PostgreSQL, Vault or GCP account for the basic example. Bundle or reproducibly resolve compatible signed local infrastructure; no hidden downloads during offline operation. Development signing keys are generated or configured locally, clearly labelled and never accepted as production trust roots. Persist state in a documented project-local directory; support explicit reset with confirmation. Demonstrate restart recovery and actual invocation. Add an optional AI example using a documented local model provider and an optional human-work example with a real workspace. Do not claim mock inference is a real model evaluation.

## 5. GCP Cloud Run deployment

Reuse PR-11 deployment implementation and qualified infrastructure profiles. Support explicit project, region, service, image registry, runtime service account, production infrastructure and resource policy. Check authentication, IAM, enabled APIs, registry and external durable state/task services before deployment. Use existing supported cloud tooling or APIs; do not build a proprietary cloud orchestrator. Use least privilege, authenticated ingress by default, secret references (not secret values in images/config/logs), immutable image digests and verified application/infrastructure signatures. Provide dry-run/plan output before billable or destructive actions; require explicit confirmation or `--yes` for unattended deployment. Do not automatically grant broad IAM roles or enable public access. Use external durable scheduling/state for Cloud Run; no dependence on an idle request container. Validate actual revision readiness and invoke a smoke capability. Demonstrate restart/revision replacement and compatible rollback. Document cleanup commands and costs. If credentials are unavailable, run offline plan/package tests and mark live deployment blocked; never claim success from mocks.

## 6. Documentation deliverables

Root README.md is the product front door, not a PR status dump. Include concise value proposition, architecture diagram, installation, five-minute quickstart, example output, local-to-cloud deployment, links to documentation, supported platforms, licence and honest limitations. All commands must match released CLI behaviour.

Create or consolidate:

- `docs/getting-started.md`: install, init, validate, build, run, invoke, test, export.
- `docs/cli.md`: complete command reference, options, exit codes, config precedence, examples; generate/check against CLI help where practical.
- `docs/application-authoring.md`: canonical JSON, flows, agents, knowledge, SoRLa, human work, typed capabilities, permissions, UI, artefacts and tests.
- `docs/infrastructure.md`: local/enterprise/sovereign profiles, provider composition, secrets, signing and resource budgets.
- `docs/deploy/gcp-cloud-run.md`: prerequisites, deployment, authentication, durable execution, logs, upgrades, rollback, cleanup and troubleshooting.
- `docs/deploy/offline.md`: signed offline installation and dependency handling.
- `docs/extensions.md`: add capability/provider/adapter without changing frozen kernel; real example.
- `docs/troubleshooting.md`: invalid JSON, signature errors, missing providers, resource admission, P3 toolchain, cloud authentication and model quality.
- `CONTRIBUTING.md`: Rust workspace, build/test workflow, architectural boundaries and evidence process.
- `examples/README.md`: runnable examples and prerequisites, including invoice, conveyancing and network assistant where qualified.

Keep architecture/ADR/evidence documents available but separate from user-facing onboarding. Include actual sample outputs and link to existing architecture pack rather than duplicating it. No invented features, URLs or performance claims.

## 7. Release and CI

Produce installable `fastgentic` releases for qualified platforms (at minimum the actual development platform and Linux deployment target; qualify macOS arm64/x86_64 as available). Document source installation and supported binary installation. Do not advertise unbuilt platforms. Include checksums, signatures/provenance where supported, licence notices and version metadata. Release packaging must not expose `p3-feasibility-host`, `fastgentic-host` or `fastgentic-compiler` as required user-facing tools. Test from an extracted release in a clean temporary directory with only documented prerequisites. Ensure no accidental dependency on repository paths, target/release siblings or developer credentials. Retain internal regression and security suites. CI must execute README quickstart commands and validate documentation links and command examples. Use bounded timeouts and clean up spawned services.

## 8. Acceptance tests

1. `fastgentic --help` and `--version` work; no Hello World placeholder.
2. Clean installation exposes one supported public executable; local quickstart succeeds without sibling binaries or cloud credentials.
3. Init, validate, build, inspect, run, invoke, test and export exercise real compiler/runtime functionality; exported canonical JSON matches expected bytes.
4. Build and run a composed infrastructure profile through the same CLI.
5. Invalid definitions, missing dependencies, invalid signatures and failed tests produce useful diagnostics and nonzero exits.
6. Restart local runtime and recover a durable execution; no duplicate side effects.
7. Existing invoice, conveyancing and network reference apps run via public commands where their prerequisites are satisfied.
8. Production packaging contains only necessary runtime dependencies and no secrets; verify image startup and health.
9. GCP dry-run is deterministic and does not mutate cloud resources. Live deployment, authenticated smoke invocation, status, logs and compatible rollback are demonstrated with authorised infrastructure; otherwise explicitly blocked.
10. Existing host/compiler freeze guarantees, extension tests, WASI P3, resource limits, signature checks and isolation remain valid. Requalify any changed executable rather than misrepresenting its digest.
11. README quickstart and all documented core CLI examples are tested in CI; documentation links resolve.
12. A new developer can follow the README without consulting PR evidence or invoking internal binaries. Record actual first-run steps, prerequisites and timings, not invented usability results.

## 9. Out of scope

New core abstractions, new workflow engine, proprietary cloud orchestrator, new GUI IDE, vendor-specific kernel logic, silent P2 fallback, broad provider rewrites, and pretending unsupported platforms or live deployments are qualified.

## 10. Definition of done and evidence

Deliver CLI implementation, release packaging, documentation, examples, tests and `docs/evidence/PR-13.md` containing exact commands, actual outputs, test results, release inventory, binary digests, architecture decisions, cloud validation evidence and outstanding blockers. Record any differences from the proposed command syntax. Move PR-13 to `prs/done` only after mandatory gates pass. Do not close it solely because help text, scaffolding or README exists. If cloud credentials are missing, finish independent work and leave the live gate explicitly open.

## Codex instruction

Implement PR-13 after prerequisite gates. Treat the developer experience as the product contract. Reuse existing qualified implementation, remove the placeholder public entrypoint, and make the documented local-to-cloud journey executable. Ordinary compatible dependency installation and isolated tests are authorised; live cloud mutations require an explicitly authorised project and deployment plan. Do not silently alter architectural invariants. Report blockers with concrete evidence.
