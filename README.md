# Fastgentic

**Your flight was cancelled. Get home.** The last train costs £145. A flight gets you to London fifteen minutes earlier for £385. Which one can you take under company policy? Run the first part of the Travel Disruption Assistant and get an answer from a signed Fastgentic business flow.

The full PR-15 journey brings together an agentic worker, retrieved travel policy, a case system of record, MCP travel tools and two human decisions, exposed through A2A. Today you can assess a fare, open a disruption case and recover the traveller’s recorded choice after a local restart. [Travel example and implementation status](examples/travel/README.md)

## Install and run locally

The package targets Apple Silicon macOS and x86-64 GNU/Linux. Have Python 3.11+ and OpenSSL 3 on PATH. If you have Cargo but haven’t installed cargo-binstall yet, run:

```sh
cargo install cargo-binstall --locked
```

Once the first release is published, install Fastgentic and check the bundled tools:

```sh
cargo binstall fastgentic
fastgentic doctor
```

Until publication, use a qualified release archive. The CLI carries its compiler, kernel and composition tools. The first invocation unpacks them into a private cache. A measured clean-room hello quickstart took 120.8 seconds including compilation and tests. Starting a previously built application skips compilation. [Offline installation and prerequisites](docs/getting-started.md)

## Try the travel assistant

With the example-enabled release installed, start a project and run it:

```sh
fastgentic init trip --example travel
cd trip
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

From another terminal in the trip directory, ask about each alternative:

```sh
fastgentic invoke travel.assess --input input.json
fastgentic invoke travel.assess --input flight.json
```

Each invocation checkpoints after checking the option ID. Run `fastgentic resume EXECUTION_ID` with the ID returned by each runnable receipt. The train is within policy. The flight receipt names policy TRAVEL-4.2 and flags the manager decision. The [example walkthrough](examples/travel/README.md) includes both test cases and a canonical JSON round-trip.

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

The [embedded release quickstart](docs/sdk/release-quickstart.md) runs the same signed network application from a Node client and a React shell. The React Native example builds for iOS and Android. Device qualification is pending.

## Package and deploy

`fastgentic package application.wasm --target oci` produces a signed offline OCI artifact. A Cloud Run image uses a separate production configuration, external execution store and authenticated scheduler. The cloud plan and image build context can be inspected offline. [Offline installation](docs/deploy/offline.md) · [Cloud Run](docs/deploy/gcp-cloud-run.md)

[Command reference](docs/cli.md) · [Authoring applications](docs/application-authoring.md) · [Infrastructure](docs/infrastructure.md) · [Extensions](docs/extensions.md) · [Examples](examples/README.md) · [Troubleshooting](docs/troubleshooting.md) · [Architecture](ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

Third-party notices accompany each release.

## Licence

Fastgentic is available under the [MIT License](LICENSE).
