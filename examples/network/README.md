# Network examples

The prepared Network Desk uses the existing React topology/assistant frontend and real signed WASM through the native SDK gateway. It does not package every separate CLI incident/MCP scenario.

Check the [native publication and qualification inventory](../../docs/demos/status.md). After installing the compatible qualified native preview CLI on Apple Silicon macOS:

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@main:examples/network/demo.json
fastgentic demo run network
```

Use `fastgentic demo credentials network SESSION_ID --show` privately for its local access token. No model, Node/Python installation or checkout is required. See [session, update, resume and cleanup guidance](../../docs/demos/README.md).

The original [embedded React desk](../embedded-react/) remains the source-development consumer. The broader CLI network incident/MCP workflow still needs model, policy-index and simulated calendar-service provisioning before it has its own complete prepared manifest.
