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

Start the **full website in manual mode**:

```sh
node examples/house-buying/start.mjs target/my-house
```

Keep that terminal running and open the printed **Sale and dates** URL in your browser. Choose a perspective and enter its credential from `target/my-house/sale/credentials/ROLE` (`buyer`, `seller`, `buyer_firm`, `seller_firm` or `estate_agent`). Use separate browser profiles for independent participants. Navigate to **Funding and gifts**, **Contract review**, **Seller enquiries**, **Estate portfolio** or **Cited advice** using that workspace's own issued credential. Perspective selection grants no permission. The launcher carries already-approved messages between firms; people still make their own decisions and sign instructions. [Manual role and signing walkthrough](../../examples/house-buying/README.md)

To watch the **complete browser journey** with explicitly labelled synthetic participants, start a different fresh session:

```sh
node examples/house-buying/start.mjs target/my-house-autoplay --autoplay
```

Chromium performs real authenticated website actions, actual local inference and independent document approval. The journey exercises buyer and seller service restarts, a fraud hold and recovery before registration. Pause/resume or take over using the website header; add `--pause-at-review` to stop before the first legal review. The terminal prints the independently authenticated **Operator explorer** URL and its separate credential file when serving begins. Inspect actual executions, signed definitions and owned-process restart controls there.

Cold source preparation and the exhaustive journey take time: the qualified full run took about **50 minutes including preparation**, while a prepared five-to-eight-minute presenter walkthrough is a separate experience. `--tour --headless` is only a short accepted-offer introduction, not the complete transaction. Use a new directory for every new visitor; existing sessions are never overwritten.

Stop with **Ctrl-C** to close owned services and keep the durable case. Resume in the same configured terminal with:

```sh
node examples/house-buying/start.mjs target/my-house --resume
```

The original runtime pins and private session directory are required. After restarting your terminal, repeat the four `export` commands above. A new directory resets only the new visitor; keep earlier directories until their evidence is no longer needed. A stopped or divergent autoplay can also be resumed manually with its original directory.

[Detailed setup and troubleshooting](../../examples/house-buying/README.md) · [Presenter walkthrough](../../examples/house-buying/presenter.md) · [Verified journeys, screenshots and measured limits](../../docs/evidence/PR-20.md)
