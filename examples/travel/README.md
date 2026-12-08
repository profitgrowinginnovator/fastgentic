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

## Open a case and record the traveller’s choice

With the service running, open the synthetic FG101 case. Its saved preferences and original flight are returned with status `awaiting_choice`. Choose one of the two alternatives:

```sh
fastgentic invoke travel.open_case --input case.json
fastgentic invoke travel.choose --input choose-flight.json
fastgentic invoke travel.case_status --input lookup.json
```

The £385 flight moves the case to `awaiting_manager`. To try the train on a new case, use `choose-train.json` and set the same new `case_id` in the open, choice and lookup inputs. The train moves to `choice_recorded`. Restart the service in the same project and repeat the lookup. Repeating an identical choice returns the stored decision. A conflicting choice is rejected. A local developer identity operates this single-user example.

The signed system-of-record capability calls the SQLite provider through named statements. A transaction writes the case and its audit event together. The business database lives at `.fastgentic/state-sql/business.sqlite`, separate from execution checkpoints. The project’s declarative schema is in [schema.sql](schema.sql).

## Test and round-trip the signed application

```sh
fastgentic test application.json
fastgentic export application.wasm -o exported.json
fastgentic build exported.json -o rebuilt.wasm
fastgentic export rebuilt.wasm -o second.json
cmp exported.json second.json
```

## Exercise the synthetic MCP supplier

From a checkout, install the pinned Python client/server dependencies into a virtual environment and run the integration check:

```sh
python3 -m venv .venv-travel
.venv-travel/bin/pip install -r scripts/pr08/requirements.txt
.venv-travel/bin/python examples/travel/mcp/check.py
```

The supplier uses MCP Streamable HTTP on loopback with a disposable bearer token. It reports the cancelled FG101, searches both alternatives and records simulated reservations in a temporary SQLite database. Replaying the same case and option returns the original reference across a supplier restart. A different option for an already booked case is rejected. The database represents the mock supplier’s reservations.

With the [qualified outbound profile](../../docs/evidence/PR-08.md) and [pinned host](../../docs/evidence/PR-11.md) present, append `--signed-client` to exercise all three tools through the WASI MCP client. The standalone supplier test has a booking grant solely to test that interface. The application policy flow has no such grant. The end-to-end journey still needs the approval-controlled booking call.

## Remaining traveller journey

The fare assessment uses the two fixed offers in the signed application. It performs no search or booking. PR-15 remains open for the authenticated human-task lifecycle, wiring the MCP tools into the approved business flow, policy retrieval, recorded recommendation, traveller and manager tasks, and idempotent booking after approval. The existing A2A adapter implements SendMessage. Its handler returns method-not-found for GetTask and rejects follow-ups carrying taskId or contextId. A client cannot yet watch this travel case through both pauses.

The next slice is to bind traveller and manager identities to expiring, durable human tasks. Then bind authenticated travel MCP tools and policy retrieval, attach the recommendation worker with no booking grant, and qualify the manager and retry paths. A2A status and continuation need tenant- and actor-bound execution access. The local work can proceed independently of Cloud Run and mobile qualification.
