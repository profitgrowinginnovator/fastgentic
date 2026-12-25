# Network operations

Open the [webchat preview](../../docs/demos/network-travel.md#network-operations)
and follow the Leeds incident from diagnosis to a simulated reroute.
Check the available capacity, then keep the route or roll back. The
[workspace](workspace.json) uses the same renderer as Travel. The
[signed flow definition](decisions.json) controls the decision order.
No real network equipment is connected.

This preview needs an installed CLI with startup record migrations.
Version 0.5.2 predates that feature. Follow the [demo guide](../../README.md#network-operations-and-travel-preview)
once a compatible CLI and signed example are published.

## Verify the package

From the repository root, run `fastgentic demo check-manifest examples/network/demo.json`.
The version 2 [descriptor](demo.json) pins the [launch plan](launch.json).
The compiler embeds startup migrations from [webchat.json](webchat.json)
in the application WASM. The simulated journey requires no credentials.
For signed local and GitHub preparation, see the [operator guide](../../docs/operations/self-describing-demos.md).

## Historical coverage

The original [embedded React desk](../embedded-react/) remains the source-development consumer. The broader CLI network incident/MCP workflow still needs model, policy-index and simulated calendar-service provisioning before it has its own complete prepared manifest.
