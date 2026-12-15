# RD-7 implementation evidence

## Execution-state recovery

The SDK and native ingress expose the same authenticated execution-state
query. It reuses the durable record revision and application digest. With
no cursor, or with an older cursor, it returns the current authorized
snapshot. An equal cursor omits the snapshot and a cursor ahead of the
durable record fails. The read does not wake execution or deliver an event.
The application digest is read from the stored execution and verified against
the retained signed release before returning content. The same verification
protects keyed replay receipts.

SDK invocations may send an explicit idempotency key through the existing
host path. The host binds it to tenant, actor, route, contract and the
original input. Repeating a keyed call reads the durable receipt. It does not
send a second input to the application. Explicitly keyed invocations require
an execution store.

This work provides snapshot resynchronization. It has not yet qualified
durable conversation/message history, live JSON-render patches, the complete
streaming envelope or generic server-authorized UI action references.

## Signed local checks

The signed browser workflow paused for independent approval and restarted
after the reviewer submitted the event. A passive read recovered the
runnable revision of the same pinned execution. A second tab's matching
cursor returned no duplicate snapshot. Reusing the original invocation key
returned the same execution after restart. A changed input under the same key,
a future cursor and the reviewer's unauthorized state read were rejected.
The signed v1 approval completed after the restart. Gateway SHA-256
`be30e7209a0fc4776d10b12e6f4f287266640c9452d396dc1adefb5108bfb997`.

The reconstructed signed WASI P3 adapter ran against the existing
network lookup and SQLite binding. A legacy AG-UI client received its
previous text lifecycle. A client opting in through `forwardedProps`
received one standard `STATE_SNAPSHOT` with the explicitly configured
`node` field. The adapter omits unsupported values and bounds field
count and serialized bytes. This is a result projection, with no replayable
token history. [AG-UI event reference](https://docs.ag-ui.com/concepts/events)

The adapter component SHA-256 was
`a4e6de4b750fb33abcd5152710977d4c2c603ad4bd1d403c64ad48cd5d7634b9`.
SDK conformance covers invalid cursor or execution identity, duplicate
snapshots, oversized values, nested values and prototype keys. The milestone
remains active for conversation history, UI patches and server-issued action
references.

## Transition journal and signed presentation

The browser exercised a signed nested JSON-render card and showed its
decision row update after approval. The compiler and gateway constrain
bindings to existing text properties. The SDK suite passed 52 tests.
Native CLI, ingress and compiler Clippy passed with warnings denied.

The signed PostgreSQL qualification recovered an execution pinned to v1
after ingress restart and v2 activation. Its saved cursor returned the
ordered later transitions. Rollback reused the same ingress image
`sha256:79f69c4b16214f93bec3ed45cf13d42d0f8faca2b15eb0fc940c1677b3ffe5ff`.
The ordinary PostgreSQL build was rejected for unsupported imports. The
successful run used the repository's P3-only native TLS build command
`python3 scripts/pr10/build-native-tls.py --postgres`.

Conversation and message history, a complete streaming envelope, generic
server-issued action references, and human design review remain open.

## Independent review follow-up

The canonical state endpoint returns a replacement snapshot with cleared
output when a caller loses a data grant, even if the caller presents the
current revision. The signed browser fixture passed that same-cursor case
with host SHA-256
`3f331f95dc4a541052f91dcc9ca236c817e862f445a128030c2d2d69dfe411da`.
The SDK reads legacy wrapped presentations and rejects an artifact digest
change across journal pages. All 54 SDK tests passed.

The final host unit tests also verified that idempotent replay accepts
transport formatting differences while distinguishing duplicate keys,
different numeric tokens, and whitespace inside strings. All six host tests
passed, along with native CLI and ingress Clippy. Legacy observation profiles
still use their own output policy. PostgreSQL polling at production load
remains unqualified.
