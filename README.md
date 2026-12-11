# Fastgentic

**Your flight is cancelled. The airline has booked you a complimentary seat on hold.**

There’s a £145 train to London at 21:05. A £385 flight gets you there fifteen minutes sooner. Your company pays up to £250. Pick the flight in the [travel demo](#try-the-travel-assistant), pull the plug halfway through, and start the service again. Your choice is still there. So is the need for a manager’s approval. Even WebAssembly can’t sign your expense report.

Fastgentic is a fast, security-focused agentic framework for business work that can outlast a process. An agent can research a choice, a deterministic rule can set the spending limit, and a person can decide what happens next. A small Rust host runs signed WebAssembly applications with scoped permissions and resource budgets.

## What you can build

| When your application needs to… | Use Fastgentic to… |
| --- | --- |
| Follow a rule, exercise judgment, or do both | Run a deterministic flow, give an agent a bounded set of tools, or put the agent inside a flow with explicit approval gates. |
| Answer from company knowledge | Retrieve access-controlled documents with RAG and return citations alongside the answer. |
| Keep records without an external business system | Have an AI author a declarative system of record with entities, named queries and commands. Review its schema and policy before compiling it. The travel example stores its own cases and audit events. |
| Manage human work | Let an agent request a qualified worker, suspend while the task is claimed and reviewed, then resume with the worker’s decision. A reviewer can also delegate research to an agent. |
| Work with tools, models and other assistants | Call MCP tools or expose capabilities to compatible MCP clients, including personal assistants. Use A2A for agent-to-agent requests and a model provider for local or enterprise LLMs. Client support varies by protocol and operation. |

[Invoice, conveyancing and network examples](examples/README.md) · [Human work](HUMAN_WORK.md) · [Protocol evidence](docs/evidence/PR-12.md)

## Install and run locally

The v0.2.0 release builds run the travel demo on macOS, Windows and GNU/Linux, on both x86-64 and ARM64. That published CLI requires Python 3.11+ and OpenSSL 3 on PATH. The native candidate removes that runtime dependency; its exact target qualification is recorded in the release evidence. The source examples use the matching native CLI candidate and Node.js for interactive demos. If you have Cargo but haven’t installed cargo-binstall yet, run:

```sh
cargo install cargo-binstall --locked
```

Install Fastgentic and check the bundled tools:

```sh
cargo binstall fastgentic
fastgentic doctor
```

The CLI carries its compiler, kernel and composition tools. The first invocation unpacks them into a private cache. A measured clean-room hello quickstart took 120.8 seconds including compilation and tests. Starting a previously built application skips compilation. [Offline installation and prerequisites](docs/getting-started.md)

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
