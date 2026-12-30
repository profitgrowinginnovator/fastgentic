# Network operations

Open the [webchat preview](../../docs/demos/network-travel.md#network-operations)
and follow the Leeds incident from diagnosis to a simulated reroute.
Check the available capacity, then keep the route or roll back. The
[workspace](workspace.json) uses the same renderer as Travel. The
[signed flow definition](decisions.json) controls the decision order.
No real network equipment is connected.

The published 0.5.4 [preview](../../README.md#network-operations-and-travel-preview)
predates the supervised calendar. The current source requires Fastgentic 0.5.5
and matching P3 providers. Before opening the optical incident, the signed flow
checks the [synthetic calendar](calendar.json) through an authenticated
loopback [MCP tool](calendar-mcp.json). A scheduled window, different
node or unsuccessful response stops the flow before the first record write.
The session factory generates the credential and signs the allocated
endpoint. The calendar has a separate execution store and no equipment grants.

## Verify the package

From the repository root, run `fastgentic demo check-manifest examples/network/demo.json`.
The version 2 [descriptor](demo.json) pins the [launch plan](launch.json).
The compiler embeds startup migrations from [webchat.json](webchat.json)
in the application WASM. The simulated journey requires no credentials.
For signed local and GitHub preparation, see the [operator guide](../../docs/operations/self-describing-demos.md).

## Historical coverage

The original [embedded React desk](../embedded-react/) remains the source-development consumer. The broader CLI network incident/MCP workflow still needs model, policy-index and simulated calendar-service provisioning before it has its own complete prepared manifest.

## Run the scoped incident from source

With the 0.5.5 CLI, matching host, WASI P3 build tools and Ollama installed,
use a fresh project path and leave loopback ports 49312 and 49313 available.

```sh
node examples/build.mjs network
node examples/network/incident.mjs "$(mktemp -d)/incident"
```

The build writes to `network-records` under the example assets directory.
The signed topology lookup uses the public node name as its device key. A
temporary setup profile migrates and seeds the synthetic inventory before
the incident runs. The running SQL provider permits only the projected
device lookup. The PR-12 protocol fixtures use their original build and
separate data. Do not point the setup profile at an existing database.

The installed optical exercise uses a signed synthetic MCP peer. The
observation must match the reviewed incident, node, engineer, diagnostic
readings and playbook before the first record write. Signed rules compute
priority and capacity from those readings. A person still authorizes the
route change. This exercise makes no live device changes or model calls.
