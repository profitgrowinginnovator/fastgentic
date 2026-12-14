# Fastgentic

**Let AI do the research, software handle the rules, and people make the decisions that matter.**

Fastgentic brings them together in durable business applications. An assistant can find an answer, ask a person for approval, and pick up where it left off—even after a restart. Signed WebAssembly applications run on a small Rust host, with scoped permissions and a history you can inspect.

Start with a working website. Choose a flight after a cancellation, negotiate a house purchase, or ask a network assistant what connects to what. Then explore the applications behind it.

## Install Fastgentic

With [Cargo Binstall](https://github.com/cargo-bins/cargo-binstall#installation) installed:

```sh
cargo binstall fastgentic
fastgentic --version
```

Binstall selects the binary for your machine and handles signature verification. The CLI supports macOS, Windows and Ubuntu/GNU Linux on x86-64 and ARM64. You can pin a signed version with `cargo binstall --only-signed fastgentic@0.3.0`.

The prepared website demos below require **Fastgentic 0.3.0 and Apple Silicon macOS**, with a Chromium-based browser for signing. Once the CLI is installed, manual demos need no source checkout, Node, Python, Bun installation or Rust/WASI build toolchain. [Setup, preview installation and troubleshooting](docs/demos/getting-started.md).

## Try a demo

### Explore a network

Start here for a quick first look—no model download needed. Open the Network Desk, look up a device, follow its connections and inspect the assistant's saved work.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.0:examples/network/demo.json
fastgentic demo run network
```

The launcher opens the website when it is ready. Follow the [Network Desk walkthrough](examples/network/README.md) for its local credentials and things to try.

### Get home after a cancelled flight

A £145 train or a £385 flight? Choose an alternative, see how company policy applies, take the manager's seat and approve the expense. The case and booking survive a restart.

Install [Ollama 0.40.21](https://github.com/ollama/ollama/releases/tag/v0.40.21) on PATH first. Preparation downloads about **46 MB** of embedding model assets; policy retrieval uses real local embeddings. The sample travel suppliers and browser identities are simulated, so you can experiment freely.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.0:examples/travel/demo.json
fastgentic demo run travel
```

[Travel Operations Centre walkthrough](examples/travel/centre/README.md).

### Buy a house

Play the buyer, seller, either conveyancer or estate agent in a fictional £625,000 transaction. Negotiate the price, review a contract, ask for missing documents, research cited advice and work through the approvals that lead to keys and registration.

This is the full website experience: independent roles, real local AI, tracked DOCX review and signed handoffs between firms. Use separate browser profiles to experience each participant's perspective. Completion and registration are simulated; no money or property moves.

Install **Ollama 0.40.21**, allow **16 GB RAM and at least 8 GB free disk**, and give the first preparation time to download about **3.4 GB** of model assets plus the runtime. It shows download sizes and model licences before asking for consent. Verified embedding downloads are shared with the travel demo.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.0:examples/house-buying/demo.json
fastgentic demo run house-buying
```

Find your session and read a role credential privately:

```sh
fastgentic demo sessions house-buying
fastgentic demo credentials house-buying SESSION_ID --role sale/buyer --show
```

[Roles, document samples and the house-buying walkthrough](examples/house-buying/README.md). For a guided presentation, see the [presenter walkthrough](examples/house-buying/presenter.md). The complete transaction takes longer than a short tour; optional full browser autoplay uses the [source-development setup](docs/demos/source-development.md).

### Look inside an execution

Open the Execution Explorer to follow actual signed invoice and network executions through their saved history. It is a read-only view of the work behind the website.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.0:examples/explorer/demo.json
fastgentic demo run explorer
```

[Explorer walkthrough](examples/explorer/README.md).

### Validate an invoice

Try a small signed application from a browser: submit an invoice with and without its approval flag and compare the results. This example demonstrates deterministic validation; the supplied flag does not replace an independent person's approval.

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.0:examples/invoice/demo.json
fastgentic demo run invoice
```

[Invoice walkthrough](examples/invoice/README.md).

### Come back to your work

Every `run` creates a fresh private session. Press **Ctrl-C** to stop its services and keep the case. To continue later:

```sh
fastgentic demo sessions DEMO
fastgentic demo run DEMO --resume SESSION_ID
```

Replace `DEMO` with `network`, `travel`, `house-buying`, `explorer` or `invoice`. Resume retains the session's original application and runtime. Retrieve current credentials after restarting; signing certificates in these synthetic cases last four hours.

Repeat `prepare` to check for updates, then start a new session to try the new version. [Sessions, versions and local storage](docs/demos/README.md).

## What will you build?

Fastgentic is useful when a business process combines judgment, rules and responsibility:

- **Research with context.** Retrieve permitted documents, generate an answer and return its citations.
- **Act within policy.** Give an assistant bounded tools, deterministic rules and explicit approval gates.
- **Work with people.** Claim, review, delegate and revise tasks while the application keeps its place.
- **Keep business records.** Define entities, named queries and commands with scoped permissions.
- **Connect systems.** Use HTTP, MCP and A2A adapters to bring existing tools and applications into the workflow.
- **Run where you need it.** Start locally and package signed applications for offline or configured enterprise environments.

[Application authoring](docs/application-authoring.md) · [Human work](HUMAN_WORK.md) · [Infrastructure profiles](docs/infrastructure.md) · [Deployment guide](docs/deploy/gcp-cloud-run.md).

Choose models with [scoped named profiles](docs/configuration-and-secrets.md#use-a-named-model-profile): keep credentials in the secrets backend and select an approved Ollama or OpenAI-compatible endpoint in configuration. The source adapter supports [streaming](docs/demos/model-streaming.md), [validated JSON](docs/demos/structured-model-output.md), [tools with approval](docs/demos/model-tools.md) and [embedding-backed retrieval](docs/demos/rig-embeddings.md). Follow the [adapter setup guide](docs/demos/signed-model-backend.md) to try these integrations alongside the prepared website demos.

## Build your first application

The CLI includes the compiler and composition tools. Start with a small echo application:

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

Then adapt an [example](examples/README.md), [embed a signed application in your app](docs/sdk/release-quickstart.md), or [add an extension](docs/extensions.md). Contributors can use the [source website setup](docs/demos/source-development.md) and [contributing guide](CONTRIBUTING.md).

[CLI reference](docs/cli.md) · [Getting started](docs/getting-started.md) · [Troubleshooting](docs/troubleshooting.md) · [Architecture](ARCHITECTURE.md).

## Licence

Fastgentic is available under the [MIT License](LICENSE). Third-party notices accompany each release.

## From local to cloud

Start with the local application above, then take the same `application.wasm` to a private Google Cloud Run environment. Give it a production infrastructure profile with trusted signing keys, TLS PostgreSQL, scoped secret references and a dedicated service account. Keep your local demo credentials and cases on your machine.

Follow the [Cloud Run setup guide](docs/deploy/gcp-cloud-run.md) to configure the `gcp` section in `fastgentic.json`, including the existing private service, registry, network and scheduler. Then build the image context and inspect the deployment plan:

```sh
fastgentic build application.json -o application.wasm
fastgentic package application.wasm --target cloud-run -o cloud-image
fastgentic deploy application.wasm --target gcp --dry-run
```

When the plan is ready, use Google Application Default Credentials and Docker Buildx from an environment with access to the private service:

```sh
fastgentic deploy application.wasm --target gcp --yes
fastgentic status --target gcp
fastgentic logs --target gcp
```

Deployment creates a candidate with zero traffic and checks its smoke response. Traffic promotion is a separate operator action; the guide also covers rollback and retained execution state. Cloud resources may incur charges.
