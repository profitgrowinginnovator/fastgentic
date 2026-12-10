# Offline deployment

A release is an OCI image layout with one signed manifest. Copy the complete layout to the destination. Supply an independently trusted Ed25519 public key. Use the native migration release on the operator machine. The qualification host targets macOS arm64. Its dynamic dependencies are the system libraries libSystem and libiconv.

For a new project initialized with the native CLI, retain `.fastgentic/development.pub.pem` separately as its development trust anchor. For a production release, use the operator-provisioned public key. Run `fastgentic install LAYOUT SITE/releases --trust TRUSTED_PUBLIC.pem`, then `fastgentic site SITE activate DIGEST`. Keep SITE private to the operator. Use `run active IDENTITY ROUTE CONTRACT INPUT.json` for new work, or specify an installed digest to direct a canary request. Activate a previous digest to roll back new traffic. Keep historical packages and trusted component roots for in-flight work. A replacement profile must retain compatible contracts, grants and state schemas. Review signing trust and revocation before restoring a historical snapshot.

For a local deployment, schedule `fastgentic site SITE wake IDENTITY` with an external OS timer for each execution owner. Due timers are delivered through the signed execution-store route. The local controller reads the durable store and starts host processes for pending work. All writers must run through this controller on the same machine. Each invocation drains its current step before activation or backup. Back up with `fastgentic site SITE backup NEW_SNAPSHOT`, retain the printed SHA-256 digest independently and restore with `fastgentic site SNAPSHOT restore NEW_SITE TRUSTED_DIGEST`. This snapshot covers the single local state mount, installed releases and active pointer. Protect snapshots as trusted operator data. Supply separate service backups and credentials for enterprise profiles.

Build a layout with `fastgentic bundle FLAT_RELEASE_DIRECTORY -o NEW_LAYOUT --signing-key SIGNING_KEY.pem`. Include the target host, application and infrastructure WASMs, signed route envelopes, operator deployment manifest and these instructions. Keep private keys and live service credentials outside the payload. Bind PostgreSQL using a separately provisioned read-only binding directory, a trusted CA and an explicitly scoped endpoint. The sovereign profile uses a privately provisioned service and registry-free distribution. The local SQLite controller is for the local profile.

## Reproduce the qualification

Run `python3 scripts/pr11/build-runtime.py` from the repository with the locked dependencies cached. The native host and compiler use Rust 1.97.0 and the Wasmtime version in Cargo.lock. The command writes their SHA-256 digests and the lockfile digest to `target/pr-11/runtime/runtime.json`. Local, cloud and sovereign infrastructure content pins are in `deployment/profiles.json`.

The local qualification consumes the PR-05 composed local infrastructure and two retained PR-09/10 fixture binaries. Build the current public CLI with `cargo build --locked -p fastgentic` or set `FASTGENTIC_CLI` to its absolute path. On macOS run `sandbox-exec -p '(version 1)(allow default)(deny network*)' python3 scripts/pr11/qualify.py`. For PostgreSQL, start the isolated PR-10 enterprise VM and run `LIMA_HOME=/private/tmp/fg09-vm python3 scripts/pr11/private_postgres.py`. Each invocation creates fresh test-only signing material. Rebuilding identical payloads with the same key reproduces the OCI digest. Different signing keys produce different release digests.

To copy through an OCI-compatible transport, use ORAS with the tag `release`. For example, `oras cp --from-oci-layout --to-oci-layout source:release destination:release` copies a signed release entirely on disk. Transferring a layout and its signature does not transfer authority to trust its signing key.

### Native scheduler and smoke job images (migration branch)

Build the job binary on Linux for the destination architecture. The dispatcher build stage installs psql on Debian slim and copies the native executable, shared libraries and licence notices into the pinned glibc runtime. The smoke job only needs a compatible runtime and CA certificates. The dispatcher retains the private ready view, read-only session and verify-full PostgreSQL settings. The smoke job requires the same operator-bound service resource, audience and workload identity as the existing job.

```sh
cargo build --release --locked -p fastgentic-ingress --features cloud-jobs --bin fastgentic-cloud-job
stage=$(mktemp -d)
cp target/release/fastgentic-cloud-job "$stage/"
docker build --build-arg RUNTIME_BASE="$PINNED_RUNTIME_BASE" -f deployment/dispatcher/Dockerfile -t fastgentic-dispatcher:qualification "$stage"
docker save -o "$stage/dispatcher.tar" fastgentic-dispatcher:qualification
python3 scripts/distribution/inspect_payload.py image "$stage/dispatcher.tar"
docker build --build-arg RUNTIME_BASE="$PINNED_RUNTIME_BASE" -f deployment/smoke/Dockerfile -t fastgentic-smoke:qualification "$stage"
docker save -o "$stage/smoke.tar" fastgentic-smoke:qualification
python3 scripts/distribution/inspect_payload.py image "$stage/smoke.tar"
```

Python in these commands runs the external qualification harness. Only promote an image after both static inspection and the authenticated job integration pass.
