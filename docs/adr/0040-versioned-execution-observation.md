# ADR 0040 — Versioned execution observation

Status: accepted for RD-7 local qualification.

Continue using the existing execution record and transactionally written
outbox for recovery. A client may ask for the current execution snapshot
using a numeric revision or request ordered transition summaries after an
opaque event identifier. The gateway authenticates the tenant and owner,
checks the current invocation grant, and verifies the execution's signed
artifact pin. A missing journal cursor triggers an authoritative snapshot
reset. The response never returns internal database sequence numbers,
producer identity, checkpoints or effect inputs.

Execution-state reads, journal reads and keyed submission replays never
resume execution or repeat an application mutation. Keyed identity remains
scoped by tenant, actor, route and contract. The host ignores formatting
whitespace between JSON tokens when transport encodings differ, while
preserving original execution input bytes. Existing signed stores can serve
execution snapshots. Journal pages require a store that implements the new
additive request.

The existing execution record has no receipt-specific grant snapshot.
Saved output is therefore returned only if the current actor holds every
grant admitted by the pinned artifact. Readers with fewer grants may
recover lifecycle metadata. A state read at the same execution revision
returns a replacement redacted snapshot when it withholds existing output,
so a client using the canonical endpoint can replace its cached content.
The older standalone observation profile retains its existing policy. Full resource-level authorization for saved
content will require immutable resource references or receipt-specific
authorization.

The signed AG-UI adapter may project a bounded set of configured scalar
fields into the standard `STATE_SNAPSHOT` event when the client requests
the Fastgentic state-snapshot option. The option grants no permissions.
The existing text-only sequence remains available. Execution snapshots and
outbox summaries do not represent a resumable token stream.
[AG-UI event reference](https://docs.ag-ui.com/concepts/events)

A signed presentation may bind an allowlisted text property to a scalar
field in the authorized execution output. The gateway derives only
replacement patches for existing catalogue text fields and includes the
execution revision. The shared JSON-render frontend applies the same
bounds and keeps action wiring outside the patch surface.

## Conversation and action references

The first execution is the conversation anchor. Later turns use the same
execution store and carry an optional anchor reference. Creation checks the
anchor's tenant, owner, route, capability, contract, release digest and
policy. This keeps old records readable and avoids a separate conversation
database. The signed definition must opt in and name a current conversation
grant. A submission must also pass the gateway's current public route
authorization. It uses a caller key scoped to the owner and conversation.
The existing execution revision and worker fence guard concurrent starts.

The conversation page orders turns by durable creation order and uses
execution identifiers as cursors. Message references resolve to the original
input or committed output through an authenticated read of the pinned
execution. That read verifies the signed release, conversation membership,
current conversation grant and the release's data grant ceiling.

A signed JSON-render action may bind a bounded input object to a wait on
the same execution capability. The gateway hashes the tenant, execution,
release digest, durable revision and action ID into a reference. The
reference is an identifier. The gateway independently rechecks the current
signed policy, actor and delivery grant on publication and redemption.
An assigned actor may list available action references without access to
the owner's presentation or output. The existing transaction checks the
wait and revision before applying the signed input. A flow can then invoke
another capability using its existing delegated grants. The API accepts no
caller-selected target, payload or subscription during redemption.
Raw delivery rejects waits declared by a signed presentation action.
Unreadable or oversized signed definitions also fail closed.

The signed presentation and structured fallback in a journal response
come from the same authorized execution snapshot. The store reports the
revision observed with the journal page, so subscribers keep polling if a
new terminal state committed after that page was read.

The SDK observation envelope uses version 1. It maps committed fallback
output to the AG-UI text message lifecycle and lifecycle metadata to
`STATE_SNAPSHOT`. It uses the standard `CUSTOM` event with
`fastgentic.presentation.v1`, `fastgentic.transition.v1`,
`fastgentic.action-result.v1`, `fastgentic.tool-activity.v1`,
`fastgentic.human-task.v1`, `fastgentic.citations.v1`, and
`fastgentic.notifications.v1`. The tool event contains only transition
metadata. The action result marks durable delivery. Citations and
notifications read signed, allowlisted output references with signed labels.
The journal stores transitions and committed output. It reconstructs these
projections on reconnect. Live model token deltas and external notification
delivery are outside this journal.
[AG-UI event reference](https://docs.ag-ui.com/sdk/js/core/events)

## RD-9 browser transport

The local SDK gateway also accepts `Accept: application/x-ndjson` on
`POST /execution-transitions`. Each line is one existing journal page.
The JSON representation remains available to old clients, and the SDK
uses it when a gateway responds with JSON. The webchat uses the
progressive representation for live execution transitions, signed
presentation updates and committed replies.

The negotiated representation uses the existing owner authorization
and signed execution pin. The gateway checks the session after entering
the journal read gate, before queuing a page and before emitting it.
Logout revokes the session held by active streams. The gateway permits
eight concurrent journal streams, up to twelve pages per response, one
queued page per stream and a twelve-second delivery window after the
initial authorized read. It releases the shared execution permit
between reads so actions and cancellation can proceed.

The client validates each page against the previous cursor and pinned
artifact and opens a new authorized response from the latest accepted
cursor when the window ends. Stream reads and retries have no execution
side effects. The established contract for transient model token
deltas remains separate.

## Durable child tasks through MCP tools

A signed infrastructure profile can publish standard MCP tools that read or
cancel an existing child task. The profile fixes the permitted submission
route, target capability, contract and operation. The request carries only
the existing opaque task identifier. Clients can reopen an MCP session and
use that identifier to recover the task's current committed state.

The MCP and A2A adapters call the same scoped child observation and
cancellation operations on the composed execution-store provider. The
provider checks tenant, actor and the recorded parent route and contract.
Read and cancellation use distinct signed grants and mounts. Cancellation
uses the provider's revision check and is safe to repeat for an already
cancelled task. The profile uses ordinary MCP tool negotiation. Experimental
MCP task-augmented requests continue to fail before dispatch. The SDK
gateway still redeems presentation actions against the signed application
and its current stored revision. No host import changes are needed.
