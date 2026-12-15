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
snapshots, oversized values, nested values and prototype keys. This run preceded the signed UI, action and conversation qualification
recorded below.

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

The journal qualification used the earlier gateway and signed stores. The
closure candidate below adds the conversation, presentation action, and
observation contracts.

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

## Closure candidate

The local candidate uses the original execution store for conversations.
The first execution anchors the thread and pins subsequent turns to the
same signed release. The gateway checks the public alias and signed
conversation grant. Message reads verify the owner, thread membership,
release and data grants. Action references are scoped to one waiting
revision and can be listed and redeemed by the signed reviewer with a
current delivery grant. The raw delivery path rejects action-managed waits.

The SDK delivers an ordered versioned observation stream with status,
redacted tool transitions, authorized fallback text, and signed JSON-render
presentation and metadata. Reconnect uses the transition cursor. The SDK
checks the store's captured revision before stopping on a terminal state.
The contract and AG-UI mappings are in [ADR 0040](../adr/0040-versioned-execution-observation.md).

Native Clippy for the CLI, compiler and ingress passed with warnings
denied. All six host tests and 58 SDK tests passed. Native boundary and
vendored WIT checks passed. The deterministic malformed-input run covered
128 generated invalid presentation patches and the byte-size limit. The
independent local review found and resolved authorization, publication,
cursor and lockfile issues. Human design review approved the desktop and
mobile light and dark screenshots on 15 December 2026.

The pinned Rig lock was updated for the existing `serde_json` dependency
edge. Locked standalone metadata without dependencies passed. Full offline
metadata reached dependency resolution and stopped at the uncached
`combine 4.6.10` archive. The new PostgreSQL component built with the
existing isolated TLS path and all 19 public imports on WASI P3.

### Signed browser and SQLite result

The integrated run passed using the recovered local implementation at
`fb99505`. It exercised a signed reviewer action, rejected raw delivery
and replay, rendered the changed nested card with text and projected
citation and notification events, then recovered the v1 conversation from
SQLite after a gateway restart with v2 active. The two turns retained
stable message references and the existing idempotent receipt. A
different actor could neither read the conversation nor cancel its turn.
The owner cancelled with the current revision. The reduced data grant
cleared saved output on an equal cursor and denied the message read. The
durable approval replayed once after the saved journal cursor.

The four desktop and mobile light and dark screenshots matched the
approved baseline byte for byte. Playwright also checked named headings,
button focus with the keyboard, Enter activation, and viewport overflow.
The final browser log and screenshots are in
`target/rd-3-recovery/rd7-conversation` of the original checkout.
The fixture scripts and signed input definitions are in
`target/rd-3-recovery/rd7-qualification`; the fixtures generate ephemeral
signing keys when run.

| Artifact | SHA-256 |
| --- | --- |
| Signed application v1 | `9e2bc6b1e039e4f1625e8d3cebfbf557190c6eb3c977f81797b15639f8d83312` |
| Signed application v2 | `abac8bae51a7056d82067c2f1b45efe3da5609b6fd9ea81285c6755a5721b346` |
| Gateway binary | `f0ca64324d49a137258ddedae8e0c3c8a4ff19be5c25fb6a5a3796dcbbf788ab` |
| Browser bundle | `cd08a2850aa97f78fe8f64348876ee7465c5ddaf5aa4423bbfe5e3bb5f554150` |
| SQLite component | `a8e973cf5b8652e9f4824d630dcc46c863833707fe8f8acaff324530250332f6` |

The final run measured 20.052 seconds for rollback activation while
the Linux ingress build was running. This is a functional measurement.
Earlier attempts timed out during heavy builds, expired the fixture's
20-second reviewer session, or omitted the owner's cancellation grant.
The successful rerun used fresh reviewer sessions, explicit cancellation
authority and a longer fixture startup deadline.

Toolchain for the browser run was Rust 1.97.0, Node 24.18.0 and Chrome
158.0.8127.109. Build and check commands used the locked dependency graph.

- `cargo build --offline --locked --release -p fastgentic -p fastgentic-compiler --bin fastgentic --bin fastgentic-compiler`
- `cargo clippy --offline --locked -p fastgentic -p fastgentic-ingress -p fastgentic-compiler -- -D warnings`
- `cargo test --offline --locked -p fastgentic-host --lib`
- `cargo fmt --all -- --check` and `git diff --check`
- `npm test` from `sdk`
- `python3 scripts/check-native-boundary.py` and the isolated WASI P3 provider builds

The signed definitions own the labels, action payloads, reviewer, text
bindings and metadata. The original and revised JSON definitions used the
same browser bundle and gateway binary. The journal reuses the execution
outbox, and SQLite's old observation route shares its paging code. The
legacy API remains available for existing deployments. The current journal
scope is committed output and durable metadata. Live inference token
replay and production polling load were outside the local run.

### Signed Linux and PostgreSQL result

The final Linux ingress fixture passed on local PostgreSQL 16. It resumed
the v1 conversation after container restart with v2 active, resolved the
same persisted message reference, completed the follow-up on v1, recovered
the terminal event from the earlier cursor and rolled back on the same
image. The fixture used Linux ingress SHA-256
`96c532da5e136de52cebd3ca8b8a1ac385d413bd1f62031d52b96b226ac6f841`,
composed WASI P3 PostgreSQL infrastructure SHA-256
`e6cb1e87250546bf9113452b25966728e8a4f456cae14f577352472dd94b0f94`,
and image
`sha256:48d220533d5d797e7e66aeae06174bfeb04e262def456deb6f9bb27f01ddf6f5`.

The test used the locked `x86_64-unknown-linux-musl` ingress build,
`python3 scripts/pr10/build-native-tls.py --postgres`, and
`bash target/rd7/qualify-ingress-conversation.sh` with disposable
containers. The original checkout keeps the output in
`target/rd-3-recovery/rd7-linux-conversation.log`.
