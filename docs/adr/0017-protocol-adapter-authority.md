# ADR-0017 — Protocol ingress and delegated work

PR-12 uses the existing application ABI for two loopback HTTP adapters. The signed infrastructure definition selects the destination capability, contract and input field. The operator binds the listener address and the bearer hash to an identity. The caller supplies a text value. The adapter checks the destination-specific delegation scope and the host checks the invocation scope. File-backed topology access runs inside the durable execution journal.

A2A SendMessage returns a synchronous agent message by default. With returnImmediately it calls the existing delegation interface, requests only the grants in the signed binding and returns a submitted Task carrying the durable child ID. AG-UI flushes RUN_STARTED before dispatch and emits an SSE completion or error after dispatch. An adapter worker handles one request. These bindings qualify the tested message and event subsets. A2A wire-level task retrieval and cancellation, discovery, resumable streams, model token streaming and public ingress would each need their own implementation and interoperability evidence.

The dispatch application exercises durable delegation independently. It spawns a child of a different signed application with explicit grants. The child and its result are addressable after restart. The parent owner can cancel the execution tree. The incident application uses a separate durable wait for its assigned field engineer, and accepts confirmation through authenticated event delivery.

Operators can roll back the signed profile or either application independently. Keep the artifacts pinned by waiting executions available until they terminate. The wire adapters require no additional native imports or changes to stored execution records.

## Detached peer signatures in the PR-19 loopback profile

A structured A2A binding can require a second signature when the sending service acts for a human. The receiver pins exactly one Ed25519 public key in its identity grant. The guest verifies the bytes of the signed statement and checks the audience, case, schema, expiry and message ID against the outer envelope before dispatch. Previously signed bindings that accept service-authenticated data retain their existing behavior.

In the synthetic property sale, the solicitor signs a private coordinator authority and a separate commitment addressed to the other firm. The receiving firm uses its signed record application to establish the currently accepted offer and the latest human date instruction. Its receipt key acknowledges that commitment. The coordinator pins both recipients’ public keys before legal work begins, independently verifies both lawyers and receivers, and requires two unexpired records at exchange. Each recipient temporarily holds its agreed terms while the acknowledgement is valid. A failed or expired exchange can obtain fresh human signatures. Once exchange commits, delayed milestone delivery uses the recorded event.

The demo qualifies this agreement on one machine with a common clock. Distributed clock synchronisation, remote endpoint authentication and receipt-key custody need deployment-specific qualification before extending this profile beyond loopback.
