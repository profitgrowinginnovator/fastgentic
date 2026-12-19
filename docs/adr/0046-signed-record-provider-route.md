# 0046. Bind a record capability to an isolated provider

Status proposed

One gateway can serve organisations whose financial evidence and legal
dossiers belong in separate databases. A fixed SQL target would require
sharing the coordinator database or running multiple gateways.

The optional SoR configuration field `provider_route` is a static
identifier in the signed definition. Omission preserves the existing
`sql` route. The validator requires the matching explicit invoke grant
when the field is present. Dispatch derives the scope from that same
route and retains the `local.sql@1` contract and transaction semantics.
There is no caller-supplied route selection, new kernel branch, ABI
change or fallback to another store on failure.

The operator provisions each provider instance with independent file
mounts and the minimum named statements. Its signed SQL capability,
tenant and grant ceilings still apply. A task query must check the
authenticated actor, tenant and case even when it returns no tasks.
Private record writes remain nested behind the signed authorisation and
human decision flow. Do not publish the raw provider or internal record
routes. A shared route name or actor label cannot vouch for a handoff
between firms. Cryptographic verification and independent organisation
trust are separate acceptance requirements.

Qualify against a second unrelated signed application and run existing
default-route applications unchanged before accepting the extension.

The [qualification record](../evidence/PR-RD-14.md) covers the signed
funding and inventory applications and a denied build without the
route grant. The inventory fixture uses a dedicated warehouse mount,
the picker identity in tenant local, and input {"sku":"A"}. It expects
17 units. A durable deployment and scoped registry are required.
The proposal remains subject to trust review.
