# Fastgentic

Fastgentic is a fast, security-focused agentic framework for business workflows. Let an agent research a decision, use deterministic rules to decide who can approve it, and checkpoint the work while a person responds. All three steps belong to one durable execution model. A small Rust host runs signed WebAssembly applications with scoped permissions and resource budgets. Build an application once and reuse it across compatible infrastructure profiles.

**Your flight was cancelled. Get home.** A £145 train gets you to London at 21:05. A £385 flight arrives fifteen minutes earlier. Company policy allows £250. Run the travel assistant locally, choose the flight, then restart the service. The case remembers the choice and still requires a manager.

The [local conveyancing showcase](examples/showcase/README.md) combines five authenticated perspectives, independent firms, real document review and an operator explorer. Its [PR-20 evidence](docs/evidence/PR-20.md) records completed local qualification and measured limits.

## Try the demos

**v0.3.0 native preview — public publication pending.** The native candidate websites have passed on **Apple Silicon macOS**, including the complete conveyancing journey with real local inference. The signed GitHub artifact publication and fresh-terminal public `prepare` / `run` tests remain pending; the commands below describe that release path and require its published artifacts. The older stable v0.2.0 CLI does not contain these commands. Follow the [publication status and actual evidence](docs/evidence/pr20-add/README.md), or use the [qualified source-development website](#buy-a-house-run-the-full-conveyancing-website) below in the meantime.

Normal manual use of prepared websites needs no source checkout, Node, npm, Python, Bun installation or Rust/WASI toolchain. The generic CLI and deployment runtime are Rust; the conveyancing standalone worker embeds JavaScriptCore. The six installer targets do not establish six-platform website support. Browser signing was qualified in Chromium; exact browser/OS versions and the remaining publication gate are recorded in the evidence.

Install [Ollama **0.40.21**](https://github.com/ollama/ollama/releases/tag/v0.40.21) on PATH for conveyancing and travel. The launcher owns a separate local model server and leaves your existing Ollama server alone. Allow **16 GB RAM and at least 8 GB free disk** for conveyancing. Preparation reports artifact sizes, pinned models and licences, then asks for consent; use `--yes` only after reviewing those terms. Gemma plus embeddings contain **3,384,764,363 bytes**; travel needs **45,961,703 bytes** of embeddings, shared by verified digest when already present. Website and native runtime artifacts are additional downloads.

### Install the native preview on Apple Silicon macOS

After [v0.3.0](https://github.com/profitgrowinginnovator/fastgentic/releases/tag/v0.3.0) is published, download its Apple Silicon executable and signature. These URLs remain unavailable until publication. Verify it before running it (Minisign is an installation tool, not a demo runtime dependency):

```sh
brew install minisign
curl -fLO https://github.com/profitgrowinginnovator/fastgentic/releases/download/v0.3.0/fastgentic-aarch64-apple-darwin
curl -fLO https://github.com/profitgrowinginnovator/fastgentic/releases/download/v0.3.0/fastgentic-aarch64-apple-darwin.sig
minisign -Vm fastgentic-aarch64-apple-darwin \
  -x fastgentic-aarch64-apple-darwin.sig \
  -P 'RWSxi+Bp0Zbwv+dZu3TQlP2yIb8z9NqXXQoAAiO9/arfwuYv+hucOTH/'
chmod +x fastgentic-aarch64-apple-darwin
./fastgentic-aarch64-apple-darwin --version
```

Install that verified executable as `fastgentic` in a directory on your normal shell PATH. Confirm `fastgentic --version` reports 0.3.0 before using the commands below. Its first invocation extracts its verified native tools into a private cache. The demo commands themselves require no environment-variable setup.

**Buy a house.** Five authenticated perspectives, independent firms, actual local inference and tracked DOCX review lead to simulated completion and registration. Run these commands from any directory:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/showcase/demo.json
fastgentic demo run conveyancing
```

Open the printed loopback website and use independent browser profiles. Read a role credential privately with `fastgentic demo credentials conveyancing SESSION_ID --role sale/buyer --show`; find `SESSION_ID` using `fastgentic demo sessions conveyancing`. [Roles, document samples and signed handoffs](examples/showcase/README.md). The complete manual journey remains available; the exhaustive qualification takes substantially longer than a brief presenter tour. Optional full source autoplay uses Node/Playwright separately.

**Get home after a cancellation.** Choose a replacement, obtain the manager decision and inspect a persisted booking in the existing Travel Operations Centre. Suppliers and browser identity selection are explicitly simulated; ranking is local and policy retrieval uses real embeddings.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/travel/demo.json
fastgentic demo run travel
```

The command opens the local Centre. [Travel prerequisites and walkthrough](examples/travel/centre/README.md).

These existing websites need no model service:

```sh
# Network Desk: signed topology lookup and owner-scoped history
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/network/demo.json
fastgentic demo run network

# Invoice: signed validation of a supplied approval flag
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/invoice/demo.json
fastgentic demo run invoice

# Execution Explorer: read-only inspection of actual signed executions
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/explorer/demo.json
fastgentic demo run explorer
```

[Network credentials](examples/network/README.md) · [Invoice scope and credentials](examples/invoice/README.md) · [Explorer access](examples/explorer/README.md). Invoice validation does not independently authorize a workforce action or payment. [Inventory of CLI-only and incomplete variants](docs/demos/status.md).

Repeat `prepare` to check for a newly published snapshot. Every `run` creates a fresh private case; Ctrl-C stops its owned services and retains its data. Resume with `fastgentic demo run DEMO --resume SESSION_ID`, using its original version and ports. Factory certificates last four hours and are never silently renewed. Sessions and credentials remain separate across demos; verified downloads can be shared. New code without matching signed artifacts fails preparation while preserving the previous install. [Versions, pinned commits, offline use, cleanup and manifest authoring](docs/demos/README.md).

## What you can build

| When your application needs to…                  | Use Fastgentic to…                                                                                                                                                                                                                      |
| ------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Follow a rule, exercise judgment, or do both     | Run a deterministic flow, give an agent a bounded set of tools, or put the agent inside a flow with explicit approval gates.                                                                                                            |
| Answer from company knowledge                    | Retrieve access-controlled documents with RAG and return citations alongside the answer.                                                                                                                                                |
| Keep records without an external business system | Have an AI author a declarative system of record with entities, named queries and commands. Review its schema and policy before compiling it. The travel example stores its own cases and audit events.                                 |
| Manage human work                                | Let an agent request a qualified worker, suspend while the task is claimed and reviewed, then resume with the worker’s decision. A reviewer can also delegate research to an agent.                                                     |
| Work with tools, models and other assistants     | Call MCP tools or expose capabilities to compatible MCP clients, including personal assistants. Use A2A for agent-to-agent requests and a model provider for local or enterprise LLMs. Client support varies by protocol and operation. |

[Invoice, conveyancing and network examples](examples/README.md) · [Human work](HUMAN_WORK.md) · [Protocol evidence](docs/evidence/PR-12.md)

## Buy a house: run the full conveyancing website

**Buy a house. Experience the future of work.** Play the buyer, seller, either conveyancer or estate agent in a fictional £625,000 transaction. Independent workspaces run real signed WebAssembly applications, local model inference, document review and A2A deliveries. Negotiate £615,000, agree a date, resolve evidence and payment-safety holds, then reach simulated completion, keys and registration. No money moves and no property is registered.

The complete source-checkout website is qualified on **Apple Silicon macOS**, with **Node 24.18.0+, Rust 1.97.0, OpenSSL 3, Ollama and the Xcode command-line tools** installed. Put their executables on PATH. Python 3.11+ is used by the source-build and toolchain preparation scripts below; the CLI and deployment runtime are native Rust. Other targets' CLI qualification does not establish qualification of this full website. The launcher downloads checksum-pinned public model assets (about 4 GB); no cloud account or paid API is needed.

From this repository's root, prepare the locked dependencies, browser and source runtime once:

```sh
rustup toolchain install 1.97.0 --profile minimal
npm ci --prefix sdk
npm run build --prefix sdk
npm ci --prefix examples/federation
npm ci --prefix examples/travel/mcp
(cd sdk && npx playwright install chromium)

export P3_DEV_ROOT="$PWD/target/p3-toolchain"
python3 scripts/install-p3-toolchain.py
python3 scripts/pr20-bootstrap-source.py target/showcase-runtime
export FASTGENTIC_RELEASE_LIB="$PWD/target/showcase-runtime/libexec/fastgentic"
export FASTGENTIC_QUALIFICATION_MANIFEST="$PWD/target/showcase-runtime/runtime.json"
export PATH="$PWD/target/showcase-runtime/bin:$PATH"
```

Start the **full website in manual mode**:

```sh
node examples/showcase/start.mjs target/my-house
```

Keep that terminal running and open the printed **Sale and dates** URL in your browser. Choose a perspective and enter its credential from `target/my-house/sale/credentials/ROLE` (`buyer`, `seller`, `buyer_firm`, `seller_firm` or `estate_agent`). Use separate browser profiles for independent participants. Navigate to **Funding and gifts**, **Contract review**, **Seller enquiries**, **Estate portfolio** or **Cited advice** using that workspace's own issued credential. Perspective selection grants no permission. The launcher carries already-approved messages between firms; people still make their own decisions and sign instructions. [Manual role and signing walkthrough](examples/showcase/README.md)

To watch the **complete browser journey** with explicitly labelled synthetic participants, start a different fresh session:

```sh
node examples/showcase/start.mjs target/my-house-autoplay --autoplay
```

Chromium performs real authenticated website actions, actual local inference and independent document approval. The journey exercises buyer and seller service restarts, a fraud hold and recovery before registration. Pause/resume or take over using the website header; add `--pause-at-review` to stop before the first legal review. The terminal prints the independently authenticated **Operator explorer** URL and its separate credential file when serving begins. Inspect actual executions, signed definitions and owned-process restart controls there.

Cold source preparation and the exhaustive journey take time: the qualified full run took about **50 minutes including preparation**, while a prepared five-to-eight-minute presenter walkthrough is a separate experience. `--tour --headless` is only a short accepted-offer introduction, not the complete transaction. Use a new directory for every new visitor; existing sessions are never overwritten.

Stop with **Ctrl-C** to close owned services and keep the durable case. Resume in the same configured terminal with:

```sh
node examples/showcase/start.mjs target/my-house --resume
```

The original runtime pins and private session directory are required. After restarting your terminal, repeat the four `export` commands above. A new directory resets only the new visitor; keep earlier directories until their evidence is no longer needed. A stopped or divergent autoplay can also be resumed manually with its original directory.

[Detailed setup and troubleshooting](examples/showcase/README.md) · [Presenter walkthrough](examples/showcase/presenter.md) · [Verified journeys, screenshots and measured limits](docs/evidence/PR-20.md)

## Install and run locally

The published v0.2.0 release was tested on macOS, Windows and GNU/Linux, on x86-64 and ARM64, and requires Python 3.11+ and OpenSSL 3 on PATH. The new native preview removes the CLI and deployment interpreter dependency; use its release-specific qualification notes. The [source examples](examples/README.md) use the matching native CLI candidate and Node.js for the interactive demos. If you have Cargo but haven’t installed cargo-binstall yet, run:

```sh
cargo install cargo-binstall --locked
```

Install the latest stable Cargo release and check its bundled tools (the native preview is published separately on GitHub):

```sh
cargo binstall fastgentic
fastgentic doctor
```

For offline installation, transfer a qualified release archive. The CLI carries its compiler, kernel and composition tools. The first invocation unpacks them into a private cache. A measured clean-room hello quickstart took 120.8 seconds including compilation and tests. Starting a previously built application skips compilation. [Offline installation and prerequisites](docs/getting-started.md)

## Try the travel assistant

**Your flight was cancelled. Get home.** The 18:40 train costs £145. A replacement flight gets you there fifteen minutes sooner for £385. Even a digital travel agent has to ask someone about that £240. Try the [source-checkout approval demo](examples/travel/approval/README.md) to play the traveller and the manager. The packaged quickstart below starts with the fare decision.

**Take the manager’s seat in your browser.** Open an Amsterdam disruption, choose the £385 flight, then try rejecting your own expense request. The worker keeps the case open for a new train choice. The inspector shows the actual policy, human decisions and booking receipt. [Travel Operations Centre prerequisites and walkthrough](examples/travel/centre/README.md) · [See the running demo](docs/evidence/pr-16/approval.png)

```sh
examples/travel/centre/start.sh
```

With the example-enabled release installed, start a project and run it:

```sh
fastgentic init trip --example travel
cd trip
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

In another terminal in the same project, open a case, choose the earlier flight, and read the saved decision:

```sh
fastgentic invoke travel.open_case --input case.json
fastgentic invoke travel.choose --input choose-flight.json
fastgentic invoke travel.case_status --input lookup.json
```

The case moves from `awaiting_choice` to `awaiting_manager`. Stop the service with Ctrl-C, restart it with the same `fastgentic run` command, and repeat the lookup. Retrying the same choice returns the stored decision. No cloud login, model download or airline account is needed.

This slice exercises the signed flow and case store with synthetic fares. The example also includes an independently tested MCP travel supplier. Connecting retrieved policy, an agent recommendation, authenticated human approvals and booking into a single A2A journey is still in progress. [Travel walkthrough, fare assessment and tests](examples/travel/README.md)

### Take the application to Cloud Run

With a signed production profile, external PostgreSQL execution store, authenticated scheduler and private GCP environment configured for your application, the public CLI stages the same application WASM at zero traffic:

```sh
fastgentic deploy application.wasm --target gcp --dry-run
fastgentic deploy application.wasm --target gcp --yes
fastgentic status --target gcp
```

The dry run is offline. Live deployment of the travel example has not been qualified. [GCP prerequisites and rollback](docs/deploy/gcp-cloud-run.md)

### Start with hello

For a first run with just the release and no model or cloud account:

<!-- hello-start -->

```sh
fastgentic init hello
cd hello
fastgentic validate application.json
fastgentic build application.json -o application.wasm
fastgentic build infrastructure.json -o infrastructure.wasm
fastgentic test application.json
fastgentic run application.wasm --profile local
```

In a second terminal in the same project directory:

```sh
fastgentic invoke hello.echo --input input.json
fastgentic inspect application.wasm
fastgentic export application.wasm -o exported.json
```

The completed execution contains the output `{"message":"hello"}` in its `output_json` field. Stop the service with Ctrl-C. The project retains its execution history under `.fastgentic/state`.
<!-- hello-end -->

## Embed in an existing app

The [embedded release quickstart](docs/sdk/release-quickstart.md) runs the same signed network application from a Node client and a React shell. The React Native example builds for iOS and Android. The starter rendered on a hosted iOS simulator and Android emulator. Authenticated lifecycle and hardware qualification remain open. [Mobile evidence](docs/evidence/PR-14.md)

## Package and deploy

`fastgentic package application.wasm --target oci` produces a signed offline OCI artifact. A Cloud Run image uses a separate production configuration, external execution store and authenticated scheduler. The cloud plan and image build context can be inspected offline. [Offline installation](docs/deploy/offline.md) · [Cloud Run](docs/deploy/gcp-cloud-run.md)

[Command reference](docs/cli.md) · [Authoring applications](docs/application-authoring.md) · [Infrastructure](docs/infrastructure.md) · [Extensions](docs/extensions.md) · [Examples](examples/README.md) · [Troubleshooting](docs/troubleshooting.md) · [Architecture](ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

Third-party notices accompany each release.

## Licence

Fastgentic is available under the [MIT License](LICENSE).
