# Run the House Buying website from source

This contributor path includes the source toolchain and optional browser autoplay. For the prepared native demo, use the [quick start](../../README.md).

## Buy a house: run the full conveyancing website

**Buy a house. Experience the future of work.** Play the buyer, seller, either conveyancer or estate agent in a fictional £625,000 transaction. Independent workspaces run real signed WebAssembly applications, local model inference, document review and A2A deliveries. Negotiate £615,000, agree a date, resolve evidence and payment-safety holds, then reach simulated completion, keys and registration. No money moves and no property is registered.

The complete source-checkout website is qualified on **Apple Silicon macOS**, with **Node 24.18.0+, Rust 1.97.0, OpenSSL 3, Ollama and the Xcode command-line tools** installed. Put their executables on PATH. The source-build and pinned-toolchain commands below use compiled Rust. Other targets' CLI qualification does not establish qualification of this full website. The launcher downloads checksum-pinned public model assets (about 4 GB); no cloud account or paid API is needed.

From this repository's root, prepare the locked dependencies, browser and source runtime once:

```sh
rustup toolchain install 1.97.0 --profile minimal
npm ci --prefix sdk
npm run build --prefix sdk
npm ci --prefix examples/federation
npm ci --prefix examples/travel/mcp
(cd sdk && npx playwright install chromium)

export P3_DEV_ROOT="$PWD/target/p3-toolchain"
cargo build --locked -p fastgentic-distribution
./target/debug/fastgentic-distribution install-p3 "$P3_DEV_ROOT"
./target/debug/fastgentic-distribution bootstrap-source target/house-buying-runtime
export FASTGENTIC_RELEASE_LIB="$PWD/target/house-buying-runtime/libexec/fastgentic"
export FASTGENTIC_QUALIFICATION_MANIFEST="$PWD/target/house-buying-runtime/runtime.json"
export PATH="$PWD/target/house-buying-runtime/bin:$PATH"
```

For a new manual or assisted sale, follow the [signed demo instructions](getting-started.md).
The historical launcher supports only recovery and the full synthetic compatibility check.

To exercise the old browser journey, use a fresh private directory. The
test runs headlessly and exits after the journey.

```sh
node examples/house-buying/start.mjs target/my-house-autoplay --autoplay --headless --exit-after-autoplay
```

To reopen an existing historical session, use its own directory.

```sh
node examples/house-buying/start.mjs target/my-house --resume
```

The original runtime pins and private session directory are required. After restarting your terminal, repeat the four `export` commands above. A new directory resets only the new visitor; keep earlier directories until their evidence is no longer needed. A stopped or divergent autoplay can also be resumed manually with its original directory.

[Detailed setup and troubleshooting](../../examples/house-buying/README.md) · [Presenter walkthrough](../../examples/house-buying/presenter.md) · [Verified journeys, screenshots and measured limits](../../docs/evidence/PR-20.md)
