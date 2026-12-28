# @fastgentic/client

FastgenticClient.runAgent sends one authenticated AG-UI request and yields validated events. Supply an HTTPS endpoint and a callback for a short-lived access token. The headless package has no React dependency.

Internal qualification build. Distribution terms and npm publication are pending owner review.

`inspectEffects(read, execution, signal, maxPages?)` collects the signed history
provider's `inspect_effects` pages (default 16, maximum 64). Supply an authenticated
read-only callback that honours cancellation and enforces request deadlines.
Revision drift or pagination failure requires a fresh read; partial data is never
returned. Privileged fields are discarded. See the React `ExecutionDetail@1`
component for a read-only presentation.

`client.inspectEffects(execution, signal?, maxPages?)` uses the authenticated
packaged SDK `/effects` route, refreshing credentials for each page. Requests
contain only the execution ID and pagination cursor. The server fixes the
operation to `inspect_effects` and strips privileged fields before returning JSON.
The existing observation profile and owner/tenant checks apply; this endpoint
is unavailable on workspace-deployment profiles. The free `inspectEffects`
collector remains available for other authorised history transports.

Use the first execution's identifier as the conversation reference.
`client.submitTurn(conversation, alias, key, input, signal?)` starts a
turn on the signed release that owns that conversation. Reuse the key for a
retry of the same input. Read the ordered turn index with
`client.conversation(conversation, after?, signal?)` and resolve an authorized
message with `client.conversationMessage(conversation, reference, signal?)`.

`client.observeExecution(execution, { after, signal })` follows a durable
journal cursor and yields versioned frames. The final frame pairs the
authorized structured result with a signed JSON-render presentation from the
same execution revision. `client.presentationActions(execution, signal?)`
lists references assigned to the current reviewer.
`client.presentationOffers(executions, signal?)` checks 1–24 distinct execution
IDs in a single read. It returns only currently authorized offers. Missing,
closed and inaccessible requests are omitted. A successful empty list
means there is nothing available among those candidates. Each offer has
its own revision. Refresh before acting on stale work.
`client.performPresentationAction(execution, reference, signal?)` submits an
issued reference through the gateway. If a response is interrupted, read
the current action list and execution revision before attempting a new
action.

When a session expires or signs out, the packaged gateway discards queued
journal frames and closes the HTTP response. Data already sent can still
be in transit. Clear private views and stop observers on sign-out. A closed
stream alone does not mean the execution completed. Reconnect with a valid
session and the last authorized cursor. A revoked token receives HTTP 401.
