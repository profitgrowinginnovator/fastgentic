# ADR-0017 — Protocol ingress and delegated work

PR-12 uses the existing application ABI for two loopback HTTP adapters. The signed infrastructure definition selects the destination capability, contract and input field. The operator binds the listener address and the bearer hash to an identity. The caller supplies a text value. The adapter checks the destination-specific delegation scope and the host checks the invocation scope. File-backed topology access runs inside the durable execution journal.

A2A SendMessage returns a synchronous agent message by default. With returnImmediately it calls the existing delegation interface, requests only the grants in the signed binding and returns a submitted Task carrying the durable child ID. AG-UI flushes RUN_STARTED before dispatch and emits an SSE completion or error after dispatch. An adapter worker handles one request. These bindings qualify the tested message and event subsets. A2A wire-level task retrieval and cancellation, discovery, resumable streams, model token streaming and public ingress would each need their own implementation and interoperability evidence.

The dispatch application exercises durable delegation independently. It spawns a child of a different signed application with explicit grants. The child and its result are addressable after restart. The parent owner can cancel the execution tree. The incident application uses a separate durable wait for its assigned field engineer, and accepts confirmation through authenticated event delivery.

Operators can roll back the signed profile or either application independently. Keep the artifacts pinned by waiting executions available until they terminate. The wire adapters require no additional native imports or changes to stored execution records.
