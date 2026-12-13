# Offline deployment

A release is an OCI image layout with one signed manifest. Copy the complete layout to the destination. Supply an independently trusted Ed25519 public key. Use the native migration release on the operator machine. The qualification host targets macOS arm64. Its dynamic dependencies are the system libraries libSystem and libiconv.

For a new project initialized with the native CLI, retain `.fastgentic/development.pub.pem` separately as its development trust anchor. For a production release, use the operator-provisioned public key. Run `fastgentic install LAYOUT SITE/releases --trust TRUSTED_PUBLIC.pem`, then `fastgentic site SITE activate DIGEST`. Keep SITE private to the operator. Use `run active IDENTITY ROUTE CONTRACT INPUT.json` for new work, or specify an installed digest to direct a canary request. Activate a previous digest to roll back new traffic. Keep historical packages and trusted component roots for in-flight work. A replacement profile must retain compatible contracts, grants and state schemas. Review signing trust and revocation before restoring a historical snapshot.

For a local deployment, schedule `fastgentic site SITE wake IDENTITY` with an external OS timer for each execution owner. Due timers are delivered through the signed execution-store route. The local controller reads the durable store and starts host processes for pending work. All writers must run through this controller on the same machine. Each invocation drains its current step before activation or backup. Back up with `fastgentic site SITE backup NEW_SNAPSHOT`, retain the printed SHA-256 digest independently and restore with `fastgentic site SNAPSHOT restore NEW_SITE TRUSTED_DIGEST`. This snapshot covers the single local state mount, installed releases and active pointer. Protect snapshots as trusted operator data. Supply separate service backups and credentials for enterprise profiles.

Build a layout with `fastgentic bundle FLAT_RELEASE_DIRECTORY -o NEW_LAYOUT --signing-key SIGNING_KEY.pem`. Include the target host, application and infrastructure WASMs, signed route envelopes, operator deployment manifest and these instructions. Keep private keys and live service credentials outside the payload. Bind PostgreSQL using a separately provisioned read-only binding directory, a trusted CA and an explicitly scoped endpoint. The sovereign profile uses a privately provisioned service and registry-free distribution. The local SQLite controller is for the local profile.

## Reproduce the qualification

Maintainers can build the source qualification bundle from a clean Apple Silicon macOS checkout using the compiled Rust controller. Cache the locked dependencies and pinned P3 tools first, and choose a new output directory:

```sh
cargo build --locked -p fastgentic-distribution -p fastgentic
./target/debug/fastgentic-distribution bootstrap-source target/deployment-source --offline
```

The controller verifies the original guest source pins, uses Rust 1.97.0 and the locked Wasmtime dependencies, builds the real native/P3 runtime, and records its hashes in `target/deployment-source/runtime.json`. It refuses to overwrite an existing bundle. Local, cloud and sovereign infrastructure content pins remain in `deployment/profiles.json`.

The active release workflow runs the native `qualify-production-image` command against an isolated TLS PostgreSQL service and pinned container image, then independently checks production packaging. Its ephemeral runner admits only the exact current main head and its dedicated production job; website jobs use a separate runner. See [the release workflow](../.github/workflows/publish-main.yml) and [local-to-cloud setup](../docs/deploy/gcp-cloud-run.md) for the required service bindings, identity and network settings. Static image inspection alone does not qualify a deployment.

Earlier PR-11 qualification helpers remain retained under `scripts/pr11` as historical compatibility checks; source-bundle construction does not claim to replace every earlier qualification scenario. Each real release fixture uses fresh test signing material. Identical payloads and the same signing key reproduce an OCI digest; different signing keys produce different release digests.

To copy through an OCI-compatible transport, use ORAS with the tag `release`. For example, `oras cp --from-oci-layout --to-oci-layout source:release destination:release` copies a signed release entirely on disk. Transferring a layout and its signature does not transfer authority to trust its signing key.

### Native scheduler and smoke job images (migration branch)

Build the job binary on Linux for the destination architecture. The dispatcher build stage installs psql on Debian slim and copies the native executable, shared libraries and licence notices into the pinned glibc runtime. The smoke job only needs a compatible runtime and CA certificates. The dispatcher retains the private ready view, read-only session and verify-full PostgreSQL settings. The smoke job requires the same operator-bound service resource, audience and workload identity as the existing job.

```sh
cargo build --release --locked -p fastgentic-ingress --features cloud-jobs --bin fastgentic-cloud-job
stage=$(mktemp -d)
cp target/release/fastgentic-cloud-job "$stage/"
docker build --build-arg RUNTIME_BASE="$PINNED_RUNTIME_BASE" -f deployment/dispatcher/Dockerfile -t fastgentic-dispatcher:qualification "$stage"
docker save -o "$stage/dispatcher.tar" fastgentic-dispatcher:qualification
./target/debug/fastgentic-distribution inspect-payload image "$stage/dispatcher.tar"
docker build --build-arg RUNTIME_BASE="$PINNED_RUNTIME_BASE" -f deployment/smoke/Dockerfile -t fastgentic-smoke:qualification "$stage"
docker save -o "$stage/smoke.tar" fastgentic-smoke:qualification
./target/debug/fastgentic-distribution inspect-payload image "$stage/smoke.tar"
```

Build the native inspection controller with `cargo build --locked -p fastgentic-distribution` first. Only promote an image after both static inspection and the authenticated job integration pass.
