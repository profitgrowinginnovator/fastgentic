# Scoped model capability discovery

The schema-1 chat request/reply remains compatible. The signed model carrier also
accepts `{"schema_version":1,"operation":"discover","profile":"review"}`.
It requires `model:discover`, `fs:model`, the exact `model:profile:review` and
existing endpoint transport grants. Chat still independently requires
`model:chat`; discovery does not grant inference authority.

The carrier derives actor/scope from verified context and its private binding.
The native adapter verifies its service token, actor, full scope and allowed
profile before refreshing configuration. It validates the refreshed profile and
operator endpoint policy on every discovery. Missing/removed profiles, changed
scope, missing handle authority and timeout return typed rejections. Discovery
never resolves a model credential, probes an endpoint or invokes Rig inference.

A `discovered` result includes provider/model identity, token/time budgets and two
sets: `declared` contains the configured modes; `available` intersects those with
caller grants and modes implemented on this route. The current signed route
serves only chat. Native Rig transport streaming does not make signed streaming,
tools, continuations or embeddings available. Neither set claims live provider
qualification. Endpoint URLs, credential references and secret values are omitted.
Caller mode grants are derived from the signed context, forwarded only by the
carrier and intersected with the native service's deployment ceiling. A caller
with discovery permission but no inference permission receives an empty
`available` set and can still inspect its authorized profile metadata.

`DiscoveryRequest`, `AdapterDiscoveryRequest`, `DiscoveryResult` and
`DiscoveryReply` are Fastgentic-owned DTOs in `provider-contracts::model`; they
contain no Rig types and reject unexpected fields. Discovery rejection uses the
same bounded `kind: rejected`/typed error shape as chat rejection. Existing
version-1 workers and existing chat replies remain unchanged.

The database SDK's chat-only backend is deliberately unchanged. It rejects
discovery as an invalid chat request rather than inventing a database result.
Production discovery needs its own authenticated profile callback integration.

The companion [neutral protocol](neutral-protocol.md) defines bounded
stream/tool/continuation semantics and the implemented native envelope-key
interface. Complete streaming, tool execution, protected continuation storage,
embeddings, production backend loading and demo migration belong to the remaining
addenda; discovery does not promote them to supported capabilities.
