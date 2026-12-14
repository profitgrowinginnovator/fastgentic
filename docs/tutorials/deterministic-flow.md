# Tutorial: run a deterministic flow

A signed JSON flow decides
whether a synthetic travel option needs a manager. It needs no model, cloud
account or database service.

## Prerequisites

Use installed Fastgentic `0.3.0` with its matching bundled compiler, registry and Travel template. Check the version and work in a new directory.

```sh
fastgentic --version
fastgentic init travel-tutorial --example travel
cd travel-tutorial
```

The template is the checked-in [`travel` definition](../../examples/travel/application.json)
and its input fixture is [`input.json`](../../examples/travel/input.json). If `fastgentic init --example travel` cannot find the template, check that the installed `0.3.0` executable can find the bundled assets from that release.

## Validate, sign and test

```sh
fastgentic validate application.json
fastgentic build application.json -o application.wasm
fastgentic test application.json
fastgentic inspect application.wasm
fastgentic export application.wasm -o exported.json
```

`build` creates a signed application artifact. `inspect` verifies the signed
component and `export` writes the canonical definition returned by that
component. The declared test covers the train decision. Keep the generated
key and trust files under `.fastgentic` private.

## Run and try a change

In terminal 1:

```sh
fastgentic run application.wasm --profile local
```

In terminal 2, from `travel-tutorial`:

```sh
fastgentic invoke travel.assess --input input.json
fastgentic invoke travel.assess --input flight.json
```

Each invocation returns a `runnable` receipt after validating the option. Run `fastgentic resume EXECUTION_ID` separately with the ID from each receipt. Read the completed receipt's `output_json`. The train returns `requires_manager: false` and the flight returns `requires_manager: true`.

Try changing `input.json` to `{"option":"unknown"}` and invoke again. The signed flow rejects the unknown option.

Stop the foreground service with Ctrl-C. To clean up, retain the project if
you want to inspect its history or use a new directory for another run. Do not
delete a project while a service is running.

## Compare canonical exports

Build the canonical definition you exported earlier and compare the resulting canonical exports. This checks the exported JSON bytes.

```sh
fastgentic build exported.json -o rebuilt.wasm
fastgentic export rebuilt.wasm -o second.json
cmp exported.json second.json
```

This tutorial demonstrates deterministic business behavior in JSON. It does
not claim an external supplier, model or human approval.
