# Native operations migration

The current migration branch has removed the Python programs from `cli/` and `deployment/`. The public Rust CLI owns local and cloud operations, offline deployment and SDK generation. The production dispatcher and smoke image run Rust binaries. Repository qualification still uses Python for fixtures and independent checks. The source inventory below names historical paths to show where each responsibility moved.


This is a migration branch. The published v0.1.0 installer and the released Cloud Run and SDK-demo workflows still require Python. Keep their documented prerequisites until superseding releases pass the gates below.

## Execution paths

| Entry point | Released path | Migration |
|---|---|---|
| cargo binstall | Signed zipapp executes scripts/binstall/launcher.py and extracts payload.tgz | A native Rust executable embeds the compressed payload. On first use it verifies the SHA-256 pin, stages in a private directory and atomically installs it. The outer asset retains detached Minisign verification. A copied native asset can bootstrap offline. |
| cargo install | Distribution bootstrap passes control to scripts/distribution/fetch.py or install.py | The published source template verifies the platform asset length and SHA-256 before execution. First download needs HTTPS curl or a prepopulated private cache. |
| Local public CLI | src/main.rs serializes arguments to cli/driver.py | Init, build, validate, test, serve, invoke, resume, reset and doctor now dispatch in Rust. Inspect and export already verified signed bytes in Rust. Build invokes the bundled compiler and signs each route with Ed25519. The host retains ownership of execution and persistence. |
| React / React Native starter | driver.py loads sdk_init.py | Rust copies the packaged SDK assets and verifies the native starter archive. JavaScript rendering remains in the frontend. Native platform runs still require their own qualification. |
| Offline site | deployment/bundle.py and deployment/local.py | Native OCI package, install with a supplied trust key, activate, run, wake, backup and restore. Restore needs the independently retained backup digest. The existing POSIX site fingerprint includes modes. Windows site recovery is unqualified. |
| Cloud application image | cli/cloud.py copies cli/ingress.py into a Python base | Native package command verifies signed routes and stages a Rust HTTP ingress beside the pinned Linux host. Set runtime_base in the operator profile. An external linux_ingress or linux_host override requires its matching SHA-256. The six-target release workflow packages both Linux executables. Confidential values are still projected from secret volumes. Inspect the actual base and resulting image before deployment. |
| Cloud control plane | driver.py invokes gcloud and cloud.py | Deploy, status, logs and rollback now call Google REST APIs in Rust. They use Application Default Credentials, reject executable-sourced credentials, and only query fixed Google API hosts. Deploy authenticates Docker buildx using an isolated Docker config, checks secret versions, scheduler identity, IAM and private ingress, and verifies the smoke receipt. A controlled API test exercised status, compatible traffic restoration and schema rejection. Authenticated live Google deployment and rollback remain open. |
| Scheduler and smoke | deployment/dispatcher/Dockerfile starts server.py which calls tick.py and psql. The smoke job executes deployment/smoke/check.py | The dispatcher and smoke Dockerfiles now start the Rust cloud-job binary. psql remains an explicit dispatcher dependency. Both native jobs were exercised on a private test network with TLS PostgreSQL and controlled metadata and service endpoints. Live Google identity and authenticated scheduler delivery remain open. |
| Release assembly | scripts/distribution/build.py calls scripts/pr13/release.py, which historically included cli/*.py and bundle.py. scripts/distribution/publish.py signs/verifies release metadata together with the CI workflow. | The Rust release publisher and assembler run development-only Python artifact and execution checks in CI. The native release assembler now omits those runtime scripts and includes the pinned Linux host and Rust ingress for offline image packaging. The release payload scanner checks before embedding. Retain existing pins and keep publication blocked until the backend and packaging migration are qualified. |
| SDK demo release | The released v0.1.0 assembler embedded start-demo.py as start.py, demo.py and support modules from PR-12/PR-14 | The migrated SDK archive contains component profiles and frontend assets. fastgentic sdk serve binds a private session token and listen grant, signs the routes and streams the signed adapter. The archive scan and both Node 24 consumer runs passed. The React/React Native npm packages and this backend archive are different deliverables. |
| Repository examples | examples/README.md uses examples/prepare.py for fixture generation. Network and MCP examples invoke Python demo, peer or client scripts. | The candidate supplies native invoice and onboarding templates. The signed artifact profile, custom toy registry and invoice MCP presentation also have public CLI preparation instructions. Full incident, model-backed case and protocol-peer walkthroughs still require migration. |
| Repository-only checks | scripts/probe-*, verify-*, test-*, scripts/pr*/ qualification drivers, scripts/audit-source.py, sdk/tests/pack.py and CI checks | Development tooling can require Python. A script embedded by a packager or called by an operator remains in scope regardless of its location. Fixture/registry generation and infrastructure packaging scripts need assessment when documenting provider author workflows. |

The five core abstractions, component ABI and host dispatch boundary are unchanged. New operational code belongs to the installer, CLI and ingress binaries. The ingress is a transport for the signed host. It cannot execute application business logic independently.

## Compatibility and release gates

Doctor reports the native backend and bundled tools. It no longer probes a Python or OpenSSL executable. The cloud observation commands use Google ADC in place of a gcloud CLI account. A workload with an attached service account can obtain credentials without a Python installation. Source bootstrap on a disconnected machine requires provisioning the matching signed native asset in advance.

The development-only inspector reads tar members, nested compressed content, ZIP members and Docker image layers, including files deleted by later layers. It checks names, shebangs, interpreter ABI symbols and parseable Python definitions or imports. These are indicators. Arbitrary packed/obfuscated executables and scripts generated at runtime require execution testing. Run it from the checkout:

```sh
python3 scripts/distribution/inspect_payload.py archive release.tar.gz
docker save -o image.tar fastgentic-qualification
python3 scripts/distribution/inspect_payload.py image image.tar
```

The Linux release job also constructs a scratch filesystem with the final installer, strace and resolved native shared libraries. It disables networking and records execve calls from the installer and its descendants. The qualification harness runs outside the image. A scanner pass on the root filesystem alone cannot establish local or cloud command compatibility.

### Additional entry points

The following paths matter when evaluating a release candidate. A repository qualification run may execute a historical Python implementation intentionally. Such a run cannot qualify its replacement.

| Paths | Classification and remaining work |
|---|---|
| scripts/binstall/{prepare,launcher,check,test_cache}.py and scripts/distribution/{bootstrap.rs,fetch.py,install.py} | v0.1.0 release creation, launcher and its checks. Keep the immutable release and regression fixtures identifiable. The current build and generated source crate no longer import or embed those scripts. |
| scripts/pr13/{acceptance,documentation,image-test,example-runs,startup-timings,references}.py | Build-side tests. acceptance.py runs an extracted CLI, including a stopped/restarted checkpoint. image-test.py drives real Podman and PostgreSQL. Rust CLI tests now exercise the cloud controls and the dedicated job image tests drive the production dispatcher. |
| scripts/pr13/{release,notices,linux-tools,api-preflight}.py, scripts/distribution/{build,publish}.py | Historical builders and test harnesses. The main publish workflow invokes the Rust fastgentic-distribution package to assemble six installers, verify signatures and publish. The public cloud-preflight command queries Google service activation and default-network policy through Rust. The hosted release matrix remains the qualification gate for the new builder. |
| scripts/pr14/{package-demo,start-demo,demo}.py, scripts/pr12/{fixture,profile_assets}.py and scripts/package-infrastructure.py | The historical assembler copied these runtime files. The native release assembler reads the reviewed SDK bundle manifest, checks component digests and creates the SQLite seed from SQL. The old package-demo.py remains available to compare its output in tests. Runtime setup and serving use the Rust CLI. Other PR-14 hosted-device, lifecycle, access-control, simulation and consumer scripts are tests. |
| scripts/install-p3-toolchain.py, cargo-v4.py, isolated_cargo.py, build-compiler-fixtures.py, build-scale-fixtures.py, run-p3-fixtures.py, qualification_binaries.py | Source checkout toolchain bootstrap, build wrappers and test fixture generation. The release CLI bundles the qualified compiler, WAC and wasm-tools. End-user application compilation uses those binaries. |
| scripts/{build-infrastructure,build-invoice,build-invoice-ai,prepare-invoice-embeddings}.py, scripts/pr09/build.py and scripts/pr12/build.py | Application/profile and fixture preparation. They remain dependencies wherever a documented repository example requires their generated inputs. |
| scripts/pr09/{claim,signed_claim,workspace,editor,with_model,durable_review,reviewer_audit}.py and scripts/pr12/{executions,peer,protocols}.py | Repository reference clients and walkthroughs. They are not in the native CLI payload. Their use in documented user journeys remains open. |
| scripts/pr10/*profile.py, *baseline.py, vault-transit.py, jetstream.py, build-native-tls.py, store-conformance.py and qualify-providers.py; scripts/pr11/{build-runtime,private_postgres,qualify}.py | Profile construction, provider qualification, system fixtures and frozen engine construction. The installed native CLI does not call them. Reproducing those source-checkout workflows still needs development tools. |
| examples/invoice/mcp-client.py, examples/network/demo.py, examples/travel/{check_case.py,mcp/check.py,mcp/peer.py,mcp/signed_client.py}, scripts/pr08/peer.py | Some act as integration clients or peers in documented journeys. Keep them in the outstanding example audit until the equivalent journeys have run with native clients. |
| scripts/audit-source.py, check-native-boundary.py, invoice_eval.py, measure-admission.py, probe-*.py, verify-*.py, test-*.py and sdk/tests/pack.py | Security, evaluation and development-only tests. They can remain after confirming release inputs never copy them. |

### Release and deployment gates

The release builder checks the immutable v0.1.0 engine inputs before assembling the native installer. The Rust SDK assembler accepts an explicit file inventory, SQLite seed SQL and a profile with signed-component digests. Its input paths resolve inside the release checkout. Runtime startup creates the session credential and local signing key.

Before publishing to crates.io, the main workflow requires the isolated PostgreSQL image-replacement test on the trusted macOS qualification runner. The runner must have its Lima enterprise VM, pinned Linux runtime inputs and qualified P3 store component. The test exports only public signed components and deployment configuration to the Linux job. The Linux gate invokes the actual release installer inside a networkless scratch container, traces application and Cloud Run packaging commands, then inspects the built image. A missing fixture or runner prevents publication.

The cloud-job integration test runs a separate peer container for synthetic metadata, the Cloud Run API and TLS PostgreSQL. The two production job images are built and inspected independently. The peer uses Python only in CI.
