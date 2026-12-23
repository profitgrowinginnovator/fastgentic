# Optional execution reads for durable assignments

Personal assignment implementation reviewed at `3136652`, 22 December 2026. Provider rollout requires qualification.

## Decision

Add an opt-in `find` operation to the existing JSON execution store protocol.
The provider looks up a key in the authenticated store tenant. A successful
read returns the existing execution response or an explicit `missing`
response bound to the requested ID and tenant. Invalid records and
transaction failures propagate as errors. The kernel checks the response
against the operation and scope. An unavailable store must never indicate
a fresh assignment.

The host derives the reference from tenant, actor, route, contract and
immutable assignment field. A matching input and current authorization
are required for an existing receipt. The client cannot select a different
actor, override assignment identity with a retry key or grant itself access.
Only an explicit invocation can create work. The existing provider
transaction arbitrates concurrent creation. This operation offers no team
ownership or claim semantics.

## Compatibility and recovery

No WIT change, schema migration, new permission or new file owner.
Existing requests and responses keep their encodings. Keep the original
`get` semantics for old callers. An older signed provider can reject
`find`. Qualify the new provider before enabling assignment keys and
restore bindings together. Roll back the profile and matching assets as
a unit while keeping the durable store and old releases. Do not resume new
writes from an older snapshot or discard newer receipts. Check a saved
receipt, an absent ID and an unavailable provider before rollout.
