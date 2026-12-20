# 0057 · Grant-bound portable record operations

Proposed for independent review · 20 December 2026

The existing SoR capability projects typed results from named statements.
A new definition previously needed matching SQL files in SQLite or SQL
strings in the PostgreSQL binding. Keep that protocol for existing signed
applications. For new definitions introduce an opt-in shape under
fastgentic.sor@1. A configuration with history is a closed record plan.

## Authority

The reviewer approves the complete concrete plan, including its namespace,
history, operation, bindings, projection and limits. The extension allowlist,
signed application, provider and authenticated caller must all authorize
the specific plan. The grant contains the SHA-256 of the normalized typed
plan emitted by this version of fastgentic-records. Treat normalization as
a compatibility boundary. Never extend an allowlist from request data.
Give administrative identities migration grants only for approved histories.
Dry runs have distinct grants. A migration applies to a physical database
namespace, including all principals in it. Use a dedicated binding per trust
boundary. PostgreSQL additionally verifies the tenant in the binding.
Application queries always bind the authenticated tenant and actor. This
initial profile supports private records. Shared case ownership needs
separate reviewed access rules.

The compiler and provider validate the plan independently. The signed guest
projects typed inputs. No string from a caller becomes SQL syntax. Only
validated lowercase identifiers with fixed prefixes, checked limits and
enumerated operations contribute syntax. Both adapters use bind parameters,
one transaction, existing file grants and the existing SQL interface.
The PostgreSQL profile uses the qualified P3 TLS builder. A plain workspace
build of the PostgreSQL guest remains inadmissible.

## Persistence and compatibility

Retain an ordered history of immutable schema digests. A dry run executes
the actual DDL and data copies inside a rolled-back transaction. Apply
serializes against migration and data access through the database lock.
Commit schema, backfill and version history together. Retry the identical
plan after interruption. Reject removed entities, columns, indexes, changed
types, constraints and changed invariants. Renames use stable storage fields
and new logical input and projection names. New fields default to zero,
false or empty text for writers pinned to old versions. A backfill copies
existing values once. It does not synchronize future writes across fields.

The transaction receipt and outbox share an immutable row keyed by tenant,
principal and request ID. Reusing a key with different plan or arguments
fails. Retain the receipt even after delivery. Consumers must track their
own delivery positions and deduplicate. A database failure after submission
may be uncertain. Preserve the kernel effect journal and reconcile using
the scoped receipt. Never issue a fresh key on uncertainty. This decision
does not provide external delivery guarantees.

Rollback switches new requests to the previous signed release, preserves
both versions and leaves additive database changes in place. For a breaking
change create a separate namespace, freeze writes, export authorized pages,
validate and import bounded transactions, reconcile counts, totals and
references, then obtain explicit cutover approval. Keep the old namespace
until pinned work drains and recovery has been tested. A destructive schema
change is outside the generated language.
