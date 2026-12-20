# 0056 · Versioned calculations in durable flows

Accepted for the local profile · 20 December 2026

## Decision

Extend fastgentic.flow@1 at the action boundary. The compiler guest and
execution guest share the same Rust validator. Existing flow definitions,
the component world, execution schema and gateway stay compatible. The
only additional checkpoint field is an optional retry ordinal. A running
execution keeps the application digest and therefore the evaluator that
was signed with it.

Use cel 0.16.1 with the Pratt parser and an empty context. Walk the parsed
tree to enforce types and a closed set of scalar operations before invoking
the library resolver. Keep the source and version in the signed definition.
Rebuild the bounded plan on demand to avoid persisting library ASTs or
trusting caller-supplied bytecode. This costs more than a checked addition.
The renderer and kernel never parse expressions.

Use rust_decimal 1.43.0 for money and time 0.3.55 for calendar arithmetic.
Neither action reads a clock. Supply dates and business identifiers as
typed inputs. Only the scheduler and existing human/child waits use wall
time. The Rust standard library may seed hash tables through WASI. Bindings
and projections use ordered maps and no rule can access randomness.

## Failure and recovery

A pure fan-out uses one immutable snapshot and computes in stable key
order. A failing branch publishes no results. Keep parallel side effects
outside this operator. Use existing branches, bounded loops, authenticated
human choices and child subscriptions for control flow. Dispatch only
through the grant-checked, journalled host. A retry needs an explicit
no-write receipt, stable caller key and a durable timer between attempts.
An unresolved host effect follows the existing reconciliation path. A
malformed completed response fails the flow and requires investigation.
A process must never infer a safe retry from silence.

The signed application, operator policy and provider must agree on key
scope, retention, currency, scale and the meaning of a no-write receipt.
No exactly-once claim applies to an external provider. A compensating
write is a separate declared effect with its own key and grants. The
existing transition audit and effect metrics expose operation and status
without emitting expressions, key values or amounts.

## Compatibility

Publish the runtime and lowering pins together in a reviewed registry.
Revert to the prior registry and application for new starts if needed.
Keep both signed artifacts available until their executions have settled.
An old validator rejects unknown actions. No change to published registry
assets or stock installer is part of this decision.

See the [flow contract](../../CONTRACTS.md) and [local proof](../evidence/PR-PC-06.md).
