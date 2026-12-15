# ADR 0040 — Versioned execution observation

Status: proposed for RD-7.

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
