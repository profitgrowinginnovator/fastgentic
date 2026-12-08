# Add an extension

Register a kind with a definition schema, runtime digest, world, permission ceiling and conformance cases. Optional lowering components are subject to the compiler sandbox. Place its manifests and WASM components in the operator's registry. Supply an explicit registry directory in fastgentic.json or FASTGENTIC_REGISTRY when building the application.

The [network incident component](../examples/network/incident.rs) implements async calls, a durable human wait and scoped delegation using the existing ABI. Its [build fixture](../scripts/pr12/build.py) installs the kind and composes network and dispatch applications. The [protocol adapter registry](../examples/infrastructure/protocol-registry.json) selects A2A and AG-UI implementations in the infrastructure profile. [Measured compatibility](evidence/PR-12.md) records the unchanged host digest. Add a signed component and conformance tests for each new implementation.
