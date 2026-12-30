# Your flight was cancelled. Get home.

FG101 from Edinburgh to London is cancelled. In the
[webchat preview](../../docs/demos/network-travel.md#my-journey), compare
the two journeys, check the fare against company policy and choose a route.
The [signed flow](decisions.json) controls who can decide and what happens
next. All bookings are simulated. Use Fastgentic 0.5.6 or later with the
[signed Travel package](../../README.md#network-operations-and-travel-preview).

Build the current source with the matching host and execution store for
[scoped wait discovery](../../docs/adr/0082-scoped-wait-discovery.md).
A separate [synthetic flight service](disruption.json) confirms the
cancellation through a [read-only tool](disruption-mcp.json) before the
passenger can open a journey. A different case, flight or status stops the
flow. The service cannot book a ticket or approve a fare.

| Synthetic alternative | London arrival | Fare | Policy TRAVEL-4.2 |
| --- | --- | ---: | --- |
| 18:40 train | 21:05 | £145 | Within the £250 limit |
| 19:30 flight | 20:50 | £385 | Manager approval required |

## Verify the package

From the repository root, run `fastgentic demo check-manifest examples/travel/demo.json`.
The version 2 [descriptor](demo.json) pins the [launch plan](launch.json).
The compiler embeds startup migrations from [webchat.json](webchat.json)
in the application WASM. The simulated journey requires no credentials.
For signed local and GitHub preparation, see the [operator guide](../../docs/operations/self-describing-demos.md).

## Historical coverage

The following contributor checks cover earlier variants retained for
migration and recovery testing. The [source-checkout approval demo](approval/README.md)
includes an A2A client, durable traveller and manager prompts, policy
retrieval and a separate booking supplier.

## Run locally

Use a CLI release that lists `--example` under `fastgentic init --help`. The [installer and prerequisites](../../README.md#install-fastgentic) apply. Everything below runs offline with the bundled registry and compiler. No model, airline credentials or GCP project is required.

```sh
fastgentic init trip --example travel
cd trip
fastgentic build application.json -o application.wasm
fastgentic run application.wasm --profile local
```

In another terminal in the same trip directory:

```sh
fastgentic invoke travel.assess --input input.json
fastgentic invoke travel.assess --input flight.json
```

Each invocation checkpoints after checking the option ID. Run `fastgentic resume EXECUTION_ID` with the ID returned by each runnable receipt. Read the receipt’s `output_json`. The train returns `requires_manager: false`; the flight returns `true`. Stop the local service with Ctrl-C. Use a fresh directory to start again.

## Open a case and record the traveller’s choice

With the service running, open the synthetic FG101 case. Its saved preferences and original flight are returned with status `awaiting_choice`. Choose one of the two alternatives:

```sh
fastgentic invoke travel.open_case --input case.json
fastgentic invoke travel.choose --input choose-flight.json
fastgentic invoke travel.case_status --input lookup.json
```

The £385 flight moves the case to `awaiting_manager`. To try the train on a new case, use `choose-train.json` and set the same new `case_id` in the open, choice and lookup inputs. The train moves to `choice_recorded`. Restart the service in the same project and repeat the lookup. Repeating an identical choice returns the stored decision. A conflicting choice is rejected. A local developer identity operates this single-user example.

New source builds package [standalone.json](standalone.json). The signed
record plans store each case, its ordered history and its receipt together
in `.fastgentic/state-records/business.sqlite`. Setup creates an empty
store. The service has only the open, choose and read plan grants.

Previously installed named-statement projects keep their original
`.fastgentic/state-sql/business.sqlite` database and [schema](schema.sql).
Keep their pinned application and provider together. Initializing a new
project does not transfer an existing case.

## Test and round-trip the signed application

```sh
fastgentic test application.json
fastgentic export application.wasm -o exported.json
fastgentic build exported.json -o rebuilt.wasm
fastgentic export rebuilt.wasm -o second.json
cmp exported.json second.json
```

## Exercise the synthetic MCP supplier

Use the official MCP SDK on Node 24. From the checkout run:

```sh
npm ci --prefix examples/travel/mcp --ignore-scripts
npm test --prefix examples/travel/mcp
```

The supplier uses MCP Streamable HTTP on loopback with a disposable bearer token. It reports the cancelled FG101, searches both alternatives and records simulated reservations in a temporary SQLite database. Replaying the same case and option returns the original reference across a supplier restart. A different option for an already booked case is rejected. The database represents the mock supplier’s reservations.

The [approval journey](approval/README.md) exercises the signed outbound WASI client with separate research and booking grants.

## Qualification status

The release commands above exercise the fare and case capabilities. The source checkout has a separate application definition for the approval journey. Its signed research and booking routes use distinct credentials. See the [current milestone evidence](../../docs/evidence/PR-15.md) for the checks that have passed.

The installed workspace requires the source host and execution store with
[assigned offer discovery](../../docs/adr/0082-scoped-wait-discovery.md).
The released 0.5.5 CLI predates that read. The synthetic disruption peer
must confirm both advertised service IDs, fares and availability before
the choice opens. Changed quotes stop the exercise. Passenger names and
amounts are public fixture data. The manager retrieves current execution
IDs after authentication. Keep this directory to one case per passenger.
