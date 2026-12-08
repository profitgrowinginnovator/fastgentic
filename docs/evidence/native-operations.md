# Native operations evidence, 2026-12-08

Local machine was macOS arm64. An isolated release tree contained the Rust CLI, qualified host/compiler, signed-component inputs and native WAC/wasm-tools. Installer and local workflow runs used an empty PATH. This machine also has a system Python installation. This run establishes empty-PATH operation, while the Linux scratch-image gate establishes interpreter absence when executed successfully.

| Check | Observed |
|---|---|
| Native installer, doctor, init, validate, build/sign and test | Passed for the hello application. |
| Inspect, export, rebuild | The exported definition was 1,055 bytes. Rebuilt WASM matched SHA-256 640135159bf8774c6b1171f14b683b4a176c680355e03aa854ec0430274892ee. |
| Local run and invoke | Unix-socket hello.echo completed at revision 2 with output {"message":"hello"}. |
| Offline OCI and installation | Signed layout 39f2bd3ed3562ae8fa058ff5b1e4bdd183d291fb9f0d14d92d991c15da799944 installed and activated. The site ran hello.echo and returned completed. |
| Backup, restore and wake | Restored snapshot f658aa9b9d80b225a559f262fc022931f5847a77bf25b418ce687ab99df56865. Wake found zero pending executions. Recovery of an in-flight execution across restart requires a separate test. |
| Native cache tests | cargo test --offline --locked -p fastgentic-release-installer passed three tests for ambiguous platform paths, corruption/duplicate rejection and eight concurrent installers. |
| Historical cloud control regression | python3 scripts/pr13/cloud-controls.py passed six tests of the old implementation. This does not qualify the new REST implementation. |
| Native ingress | Built x86_64-unknown-linux-musl on macOS. Docker Desktop 29.1.3 returned HTTP 500 for /v1.52/version. A network-isolated x86_64 QEMU guest subsequently executed the packaged binary as UID 65532 in the inspected glibc root filesystem. GET /live returned {"live":true}. Secret files held synthetic values, so this tests startup and HTTP liveness only. |
| Static scans | Prototype release payload passed. The distroless cc-debian13 image at 46bae1955087b0be4992274c775bbc94896c664fad4a45c0ab0cbbb6d4cf47ea failed on usr/share/gcc/python. The linux/amd64 base-debian13 image at b829eafe301110cc1d4e506c54a34d3bec972934911e26c10cbd2900f85ab252 passed the same layer inspection. |

Frozen macOS host was f662f93c8e92c235d3634790968b62d70c99b197bc885fe70436a5226ad58d22 and compiler was c6290eebe1386abd4d1f2f18d73d07eeb1b156b8faa2293f47c8d7dd5342ca14. The Linux amd64 host used for packaging was pinned to 31b464fc7e398ef5e20637ed3e732279db7e45b0f2bcc72e07057b1656d6a787.

Formatting, native allowlists (170 kernel and 171 host packages), vendored WIT and Clippy for the CLI, installer, ingress and native job code passed.

Gitleaks 8.30.1 scanned 554 files with zero findings. Four scanner regression tests passed, including a hidden lower-layer Python file and extensionless source.

Pending evidence includes full container deployment and authenticated deploy/status/rollback, real scheduler and smoke jobs, all SDK demo workflows, recovery with pending work, full retained regression/security tests and six-platform release qualification. No release artefact was published for this migration.
