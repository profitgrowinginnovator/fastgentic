# Your flight was cancelled. Get home.

The traveller is in Edinburgh with a cancelled flight to London. The first runnable part of PR-15 answers one question: does the alternative require a manager? The signed Fastgentic flow owns the two fares and the policy decision. The caller supplies an option ID. An unknown ID is rejected.

| Synthetic alternative | London arrival | Fare | Policy TRAVEL-4.2 |
| --- | --- | ---: | --- |
| 18:40 train | 21:05 | £145 | Within the £250 limit |
| 19:30 flight | 20:50 | £385 | Manager approval required |

## Run locally

Use a CLI release that lists `--example` under `fastgentic init --help`. The [installer and prerequisites](../../README.md#install-and-run-locally) apply. Everything below runs offline with the bundled registry and compiler. No model, airline credentials or GCP project is required.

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

## Test and round-trip the signed application

```sh
fastgentic test application.json
fastgentic export application.wasm -o exported.json
fastgentic build exported.json -o rebuilt.wasm
fastgentic export rebuilt.wasm -o second.json
cmp exported.json second.json
```

## Remaining traveller journey

The fare assessment uses the two fixed offers in the signed application. It performs no search or booking. PR-15 remains open for the travel case record and history, authenticated MCP status/search/booking tools, policy retrieval, recorded recommendation, traveller and manager tasks, and idempotent booking after approval. The existing A2A adapter implements SendMessage. Its handler returns method-not-found for GetTask and rejects follow-ups carrying taskId or contextId. A client cannot yet watch this travel case through both pauses.

The next slice is a persisted disruption case and traveller choice using the existing signed system-of-record and human-work guests. Then bind authenticated travel MCP tools and policy retrieval, attach the recommendation worker with no booking grant, and qualify the manager and retry paths. A2A status and continuation need tenant- and actor-bound execution access. The local work can proceed independently of Cloud Run and mobile qualification.
