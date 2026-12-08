# Native operations migration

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
| Cloud control plane | driver.py invokes gcloud and cloud.py | Deploy, status, logs and rollback now call Google REST APIs in Rust. They use Application Default Credentials, reject executable-sourced credentials, and only query fixed Google API hosts. Deploy authenticates Docker buildx using an isolated Docker config, checks secret versions, scheduler identity, IAM and private ingress, and verifies the smoke receipt. Authenticated deployment, traffic verification and rollback tests are outstanding. |
| Scheduler and smoke | deployment/dispatcher/Dockerfile starts server.py which calls tick.py and psql. The smoke job executes deployment/smoke/check.py | The dispatcher and smoke Dockerfiles now start the Rust cloud-job binary. psql remains an explicit dispatcher dependency. The signed provider, metadata exchange, scheduler and private smoke paths still require joint qualification. |
| Release assembly | scripts/distribution/build.py calls scripts/pr13/release.py, which historically included cli/*.py and bundle.py. scripts/distribution/publish.py signs/verifies release metadata together with the CI workflow. | Maintainer-side release pipelines still require Python. The native release assembler now omits those runtime scripts and includes the pinned Linux host and Rust ingress for offline image packaging. The release payload scanner checks before embedding. Retain existing pins and keep publication blocked until the backend and packaging migration are qualified. |
| SDK demo release | scripts/pr14/package-demo.py embeds start-demo.py as start.py, demo.py and support modules from PR-12/PR-14 | Shipped operational code, still open. The React/React Native npm packages and this backend archive are different deliverables. |
| Repository examples | examples/README.md uses examples/prepare.py for fixture generation. Network and MCP examples invoke Python demo, peer or client scripts. | User-facing example dependencies remain open. A successful basic or travel project build does not qualify all examples. |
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
