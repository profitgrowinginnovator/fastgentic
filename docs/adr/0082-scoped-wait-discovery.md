# Scoped discovery of waiting work

Local qualification decision, 29 December 2026

A public workspace should not need execution identifiers to discover a
manager's current work. Extend the existing presentation-actions read with
an opt-in route and subscription filter. Deployment identities need both
the matching discovery grant and delivery grant. Reject caller-supplied
identity, tenant, additional filters and mixed request shapes.

The execution store returns only candidate IDs from the authenticated
tenant. Both SQL providers limit the read to 25 and reject overflow above
24 before per-record checks. This bounds work but a principal granted
discovery may infer that the route exceeded capacity. Only grant this
permission to operators trusted for that queue. There is no pagination.
The host rejects malformed or repeated candidates and checks delivery
against the pinned definition and current record. It rechecks the filter
before including the submitter and authorized actions. A later write must
pass normal authorization and revision checks even after a successful read.

Travel has one fictional case per submitter. Public labels and example
amounts remain synthetic. An unknown submitter or multiple live offers
for one row stops rendering. A real multi-case directory needs authenticated
case details before it could use this layout.

No WIT, database schema or stored record format changes. Roll out a matching
execution store, host and SDK before enabling discovery. An older provider
cannot serve this request. Restore the prior pinned package and explicit
directory together on rollback. Never fall back to enumerating participants
or automatically retrying decisions.
