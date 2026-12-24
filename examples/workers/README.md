# Give a worker a stock lookup

Can a warehouse assistant check whether a search has another page without getting access to every supplier? Open [application.json](application.json) and follow the `analyst` capability.

This source exercise tests the worker contract. When packaging a worker dependency, [declare its requirements](../../docs/application-authoring.md#make-a-release-discoverable) in that component and keep model access in the operator project. The public descriptor contains no credentials.

1. The caller supplies a query of up to 32 bytes. The tool maps it to the search field. The approved plan fixes the vendor and offset.
2. The worker reads the inventory through a typed contract. Its budget allows one tool call and two turns.
3. The assistant uses the returned `more` field. The record result remains authoritative even if the model disagrees.

Compare this with the [invoice assessment](../invoice/application-ai.json), which uses the same worker runtime to check evidence and recommend review. See [how the pieces fit](../../docs/application-blueprint.md).

## Build from source

This is a developer example for the matching source CLI on Unix. It requires the reviewed WASI P3 toolchain, a registry containing the matching router and a locally built Rig executable. Use a private development directory. From the repository root, set `P3_DEV_ROOT` to your P3 SDK and `ROUTER_REGISTRY` to the directory containing the approved router pair. Put the matching CLI and wasm-tools 1.264.0 on PATH.

```sh
root="$PWD"
cargo +nightly-2026-12-05 build --locked --release --manifest-path spikes/rig-workers/Cargo.toml --features http-tls --bin rig-adapter
CARGO_TARGET_DIR="$root/target" python3 scripts/cargo-v4.py build --locked --release --target wasm32-wasip3 -p fastgentic-ai-capabilities --bin worker-runtime
fastgentic init warehouse
cd warehouse
mkdir registry
cp "$ROUTER_REGISTRY/router.json" "$ROUTER_REGISTRY/capability-router.wasm" registry/
cp "$root/examples/workers/worker.extension.json" registry/
wasm-tools strip "$root/target/wasm32-wasip3/release/worker-runtime.wasm" -o registry/worker-runtime.wasm
cp "$root/examples/workers/application.json" application.json
export FASTGENTIC_REGISTRY="$PWD/registry"
```

Check the guest digest against [worker.extension.json](worker.extension.json). Investigate any mismatch before signing. In the generated `fastgentic.json`, set `public` to `{"warehouse.analyst":"analyst"}` and set `scopes` to the reviewed permission list in `capabilities.analyst.permissions`. Keep the signing key private. Only package a native adapter you trust to run on the host.

```sh
fastgentic build application.json -o application.wasm
fastgentic export application.wasm -o recovered.json
fastgentic package application.wasm --target oci --rig-adapter "$root/spikes/rig-workers/target/release/rig-adapter" -o worker.oci
fastgentic install worker.oci releases --trust .fastgentic/development.pub.pem
```

## Exercise the installed worker

Installation puts verified files on disk. To answer queries the worker still needs a model profile, a private adapter binding and an inventory service with read grants. The [signed integration test](../../crates/provider-contracts/tests/support/stock_worker.rs) provisions test records, binds scoped permissions before signing and checks two searches with different results. Its [installation step](../../crates/provider-contracts/tests/support/installed_worker.rs) uses a fresh development key. See [qualification notes](../../docs/evidence/PR-PC-08.md) for model and test setup.

Changing a supplier or tool destination changes the plan. Review and authorize the new digest before deployment. Keep credentials and records outside the application.

## Compare an incident assessment

[incident.json](incident.json) uses the same guest binary with a different input schema, policy and grants. It flags an outage affecting more than ten people for review. It returns a recommendation. Assignment requires a human work step in the calling flow.

Use a **separate registry** for this example. Each registry binds one definition of `fastgentic.worker@1`. The stock extension expects tool parameters. The [incident extension](incident/worker.extension.json) expects an assessment and allows calls to the incident policy and model services. From the repository root, with the previous build in `warehouse` and the matching compiler on PATH, run the following.

```sh
mkdir -p target/incident-registry
cp warehouse/registry/router.json warehouse/registry/capability-router.wasm warehouse/registry/worker-runtime.wasm target/incident-registry/
cp examples/workers/incident/worker.extension.json target/incident-registry/
fastgentic-compiler build examples/workers/incident.json target/incident-registry target/worker-assessments/incident
```

This composes the test artifact. The [kernel test](../../crates/kernel/tests/support/operations.rs) signs it with a fixture key and supplies synthetic model and policy responses. For a deployment, configure a separate project with its own trusted services, scope list and signing identity.
