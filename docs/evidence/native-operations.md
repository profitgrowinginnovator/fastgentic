# Native operations evidence, 2026-12-08

Local machine was macOS arm64. An isolated release tree contained the Rust CLI, qualified host/compiler, signed-component inputs and native WAC/wasm-tools. Installer and local workflow runs used an empty PATH. This machine also has a system Python installation. This run establishes empty-PATH operation, while the Linux scratch-image gate establishes interpreter absence when executed successfully.

| Check | Observed |
|---|---|
| Native installer, doctor, init, validate, build/sign and test | Passed for the hello application. |
| Inspect, export, rebuild | The exported definition was 1,055 bytes. Rebuilt WASM matched SHA-256 640135159bf8774c6b1171f14b683b4a176c680355e03aa854ec0430274892ee. |
| Local run and invoke | Unix-socket hello.echo completed at revision 2 with output {"message":"hello"}. |
| Offline OCI and installation | Signed layout 39f2bd3ed3562ae8fa058ff5b1e4bdd183d291fb9f0d14d92d991c15da799944 installed and activated. The site ran hello.echo and returned completed. |
| Backup, restore and wake | Restored snapshot f658aa9b9d80b225a559f262fc022931f5847a77bf25b418ce687ab99df56865. Wake found zero pending executions. The retained CLI acceptance run later stopped a runnable nested execution and resumed it from a new process. It passed in 787.356 seconds, including independent assertions over execution and effect records. |
| Native cache tests | cargo test --offline --locked -p fastgentic-release-installer passed three tests for ambiguous platform paths, corruption/duplicate rejection and eight concurrent installers. |
| Historical cloud control regression | python3 scripts/pr13/cloud-controls.py passed six tests of the old implementation. This does not qualify the new REST implementation. |
| Native ingress | Built x86_64-unknown-linux-musl on macOS. Docker Desktop 29.1.3 returned HTTP 500 for /v1.52/version. A network-isolated x86_64 QEMU guest subsequently executed the packaged binary as UID 65532 in the inspected glibc root filesystem. GET /live returned {"live":true}. Secret files held synthetic values, so this tests startup and HTTP liveness only. |
| Static scans | Prototype release payload passed. The distroless cc-debian13 image at 46bae1955087b0be4992274c775bbc94896c664fad4a45c0ab0cbbb6d4cf47ea failed on usr/share/gcc/python. The linux/amd64 base-debian13 image at b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252 passed the same layer inspection. |

Frozen macOS host was f662f93c8e92c235d3634790968b62d70c99b197bc885fe70436a5226ad58d22 and compiler was c6290eebe1386abd4d1f2f18d73d07eeb1b156b8faa2293f47c8d7dd5342ca14. The Linux amd64 host used for packaging was pinned to 31b464fc7e398ef5e20637ed3e732279db7e45b0f2bcc72e07057b1656d6a787.

Formatting, native allowlists (170 kernel and 171 host packages), vendored WIT and Clippy for the CLI, installer, ingress and native job code passed.

Gitleaks 8.30.1 scanned 554 files with zero findings. Five scanner regression tests passed, including a hidden lower-layer Python file and extensionless source.

The exported Podman production image passed full layer inspection and started as UID 65532. The retained local PostgreSQL image suite passed readiness and the signed hello invocation, replaced the container, then resumed a checkpoint. Independent PostgreSQL results were one effect and one receipt. The scheduler tick assertion in this suite uses its retained Python reference and does not qualify the native dispatcher identity flow.

An offline operator installed a second signed application version (OCI manifest fea39b3381d1903257618b203d3b043900a13d3ab9ec4148cf1ed9b9fcdf9e8e), activated it, ran it, restored the earlier active revision and ran it again. The local execution table held three executions across the transitions. A real native GCP deployment dry-run completed with an empty PATH without reading cloud credentials.

The native package-profile command reproduced the reference deployment JSON, lock and Ed25519 signatures for the artifact-store binding. Four retained signed kernel tests passed. After updating webpki-root-certs to 1.0.12, cargo audit found zero vulnerabilities and one allowed unmaintained-chrono warning.

The SDK payload scan passed. The native distribution tool also constructs an SDK archive from a reviewed declarative profile and rejects component digest changes. With Node 24 and a PATH containing only the public CLI and frontend tools, the consumer installed the three packed npm packages, built the generated web starter and initialized the bare React Native starter. Through the Rust SDK server, both bundled and generated web assets reached the signed assistant and returned field-tech for edge-a. The earlier test failed on missing TLS provider initialization, which was corrected. This check does not establish mobile device qualification.

Pending evidence includes authenticated Google deployment/status/rollback, native scheduler and smoke identity flows, remaining example workflows, full retained regression/security tests and six-platform release qualification. No release artefact was published for this migration.

The native release orchestrator passes Clippy with warnings denied. The controlled native Cloud Run tests covered status, revision ownership, compatible traffic restoration with ETag and rejection before mutation on schema incompatibility. Live Google identity remains unqualified.

The SDK archive built by the Rust distribution command had SHA-256 a0491c08545dd24879afc038914db1472f16fa251ad6dffd7bdd35012a25646a. Both independent Node consumer requests passed. The signed onboarding template passed its two declared cases with an empty PATH.

[CLI command timings and assertions](native-operations/local-acceptance.log) · [PostgreSQL counts](native-operations/postgres-image.log) · [SDK consumer observations](native-operations/sdk-consumer.log) · [Hosted dispatcher and image scan](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48117723539/job/147659572961)

Linux ARM64 and x86-64 built and ran their packaged travel application in hosted CI at commit 7ce62ab. The ARM64 candidate also ran the public installer, local server and socket client, export/rebuild, OCI packaging, Cloud Run packaging and deployment dry-run in networkless scratch containers on a Debian 13 VM. Each command had a nonempty strace log. Both scratch and production image layer scans passed. The macOS arm64 publisher preparation test used a temporary Ed25519 key, a real native candidate for the running platform and metadata-only inputs for the other five targets. Cargo packaged the source crate, cargo-binstall verified the signature, and the installed CLI ran doctor. The test contacted no publication endpoint for uploads.

[Scratch execution counts](native-operations/linux-arm-scratch.log) · [Signed installation output](native-operations/signed-install.log) · [Linux ARM64 job](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48117723539/job/147660670392) · [Linux x86-64 job](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48117723539/job/147660670701)

With an empty PATH, the public CLI returned `{"approved":true}` for both the invoice template and invoice MCP presentation, and `{"text":"Hello Ada"}` for the toy extension. The Rust-packaged artifact provider stored two bytes with digest 03346f0e7990de2423a3bca5335bf92cdc0bd14bef2206b87c63f18a1e996c52. The standalone cross-platform service test passed on macOS ARM64 with the self-extracting installer.

Both native Linux job images also passed controlled identity tests on a private container network. The smoke job obtained an audience-specific fixture token, verified the candidate against the service response, reached the HTTPS endpoint, and rejected an unrelated endpoint. The dispatcher ran its read-only query over verify-full TLS against PostgreSQL; two calls dispatched one and zero executions. The test peers simulated metadata and Google's control plane. The production job binaries, TLS connections and PostgreSQL server were real. No live Google authentication or Cloud Run traffic change was exercised. [Job observations](native-operations/cloud-jobs.log)

On the hosted Windows ARM64 runner the native installer, doctor and signed travel build succeeded, then the test failed with `fastgentic: exclusive resource unavailable`. The frozen kernel maps several ownership/admission errors to that message. Its filesystem acquisition opens every ancestor directory with `File::open` before taking shared/exclusive locks. The Windows runner now executes a standalone directory-lock diagnostic before building the release. Do not relax mount exclusivity or publish the Windows candidate while this is unresolved. [Windows ARM64 run](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48117723539/job/147660670442)

The isolated probe has now run on both native Windows architectures. On each runner the scratch directory and its first two ancestors returned Win32 error 5 from `File::open(directory)`; the remaining ancestor returned error 3. Opening with `FILE_FLAG_BACKUP_SEMANTICS` provided a directory handle, but taking an exclusive byte-range lock on it returned an I/O error. The same probe acquired locks at every ancestor on macOS. The Windows hosts cannot currently enforce the filesystem ownership contract used by the travel application. [Windows x86-64 probe](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48123877872/job/147681650757) · [Windows ARM64 probe](https://github.com/profitgrowinginnovator/fastgentic/actions/runs/48123877872/job/147681651304)
