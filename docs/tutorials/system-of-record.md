# Tutorial: keep a typed system of record

To design your own schema, start with [stock and suppliers](../application-blueprint.md#model-your-own-records). The walkthrough below follows the older Travel template.

Remember a traveller's preference, offer a new route, and look up the choice after a restart. The [signed Travel definition](../../examples/travel/application.json) declares typed case operations and calls the local SQLite provider through named statements. The provider stores the business record and its audit event together. Execution checkpoints live in a separate store.

## Save and read a case

Use installed Fastgentic `0.3.0` with its matching bundled Travel template and local SQLite profile. Start a fresh project using the [deterministic flow tutorial](deterministic-flow.md). Keep the local service running. From a second terminal in the same project, use the bundled synthetic inputs:

```sh
fastgentic invoke travel.open_case --input case.json
fastgentic invoke travel.choose --input choose-flight.json
fastgentic invoke travel.case_status --input lookup.json
```

Follow the receipt for each command. If it shows `runnable`, pass its execution ID to `fastgentic resume` before moving on. Read the completed receipt's `output_json`. The first call records the bundled case `TRIP1` as `awaiting_choice`. The flight choice advances it to `awaiting_manager`.

## Restart and try a different choice

Stop the service with Ctrl-C, then run `fastgentic run application.wasm --profile local` again in the same project. Repeat `travel.case_status` with `lookup.json` to read the saved choice.

For a separate case, use a copy of `case.json`, `choose-train.json` and `lookup.json`. Set the same fresh `case_id` in all three. The train moves that case to `choice_recorded`. Repeat the identical choice to read the same saved result. A conflicting choice for that existing case is rejected.

Keep the project if you want to retain its local state. Use a new directory for a clean exercise. The [Travel example](../../examples/travel/README.md) describes the database boundary and its [schema](../../examples/travel/schema.sql).
