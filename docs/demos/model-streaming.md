# Streaming with a named model profile

Enable `stream` in the named profile and the adapter's deployment grant. Streaming
has its own permission; chat permission does not enable it. Configure the endpoint
in the operator's approved registry and grant only the profile's credential
handle. Workers send neither a URL nor a credential value.

Both anonymous and credentialed profiles use the same signed `stream` request.
The adapter refreshes configuration for every operation. A configured credential
is resolved under the same deadline, using the scoped secrets backend. Rotation
is effective on the next operation; revocation fails closed before model access.
There is no anonymous downgrade when a credential is missing or denied.

The native SDK offers `stream` for anonymous profiles and
`stream_with_credentials` when a native credential resolver is supplied. The
latter withholds a bounded suffix while checking literal and JSON-escaped key
reflection across SSE frames. The suffix is at most six times the credential's
UTF-8 byte length plus 16 bytes and the boundary needed to preserve a character.
Short replies may be delivered together at completion. The native resolver credential and
private filter buffers are zeroized when dropped.

The sink's future applies backpressure under the shared deadline. Dropping the
operation or disconnecting the framed client cancels lookup and the upstream
request. A failed sink is never called again. Fragments stay ordered, are at most
16 KiB each, and carry terminal usage, output-limit or failure metadata.

The signed worker ABI returns a bounded trace after termination. A failure keeps
previously released safe text and drops the unflushed private suffix. Its terminal
failure is preserved in the trace and journal. An interrupted inference may have
incurred work or charges; reconnecting does not authorize another inference.
The adapter never resubmits automatically.

For the production-style signed database process, use schema 3, explicit endpoint
and credential-handle policies, and protected workload assertion delivery. See
[the model backend guide](signed-model-backend.md). Anonymous profiles do not
consume a credential or workload assertion. These text-stream routes do not
execute tools or expose provider reasoning/opaque continuation data.
