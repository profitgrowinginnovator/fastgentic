# 0081 · Conditional record transitions

A caller can supply a key and a proposed change without knowing the full
stored row. The signed plan declares bounded text arguments, ordered CEL
guards over argument and prior values, complete creation values, partial
updates, an append-only event field for this operation and a projection.
The first matching branch wins. A branch without an event can only return
the existing row. Authors must explicitly compare immutable inputs on replay.

The provider resolves the authenticated tenant and principal before the
lookup. Creation uses the existing ID reservation. Updates use the read
revision and reject finalized records. The transaction writer checks the
postimage and commits it with the outbox receipt. The request identifier
binds the plan, inputs and previous revision. The journal is bounded to
4096 bytes. Overflow fails the operation. Other signed write plans remain
separate authorities, so do not grant a general writer alongside a
restricted transition.

An unmatched transition completes with JSON null before any write. The
SOR runtime translates only this acknowledged result to a terminal conflict.
A projection always produces an object. Errors after dispatch, including
database failures, retain the existing reconciliation rules. The optional
empty-get envelope in ADR 0079 remains exclusive to reads.

Install the validator, runtime and provider together. No WIT change is
required. Local templates pin each plan against the same namespace and
schema history. Only the disposable setup identity receives migration
or seed grants. Existing single-plan markers retain their original shape.
Rollback restores the previous deployment and its matching store. Never
mount a legacy database as a new empty project or infer historical owners.

Two optional guard checks bind decisions to evidence. A membership check
compares a text argument with a named property in a bounded stored JSON
array. A prefixed-key check compares a text argument with a signed literal
prefix followed by the authenticated record lookup key. Neither check
accepts a path, query or expression from the caller. An absent match
skips the branch. Malformed stored data fails closed. Both checks are
part of the plan digest and omitted for existing plans.
