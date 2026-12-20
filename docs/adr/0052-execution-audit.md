# 0052 · Separate operational observations from durable execution evidence

20 December 2026 · Proposed for independent review

## Decision

Extend the execution provider transaction. For each new lifecycle event, effect intent and recorded receipt, append a tenant-local entry in the transaction that changes state. Keep existing outbox payloads, WIT and old execution pins intact. Delivery records use the authenticated producer, creation records the initiating actor and internal work records the execution-store principal. A child retains its origin. Historical rows remain unchanged. First observation of an old execution starts a new chain with no earlier evidence inferred.

A SHA-256 checksum covers tenant, domain and exact JSON bytes, each preceded by its big-endian u64 byte length. Each entry includes the previous checksum and the execution state digests before and after the event. The first before value is null. For effect changes the execution state can be unchanged. Pseudonyms support equality within a tenant. Low entropy identifiers are guessable, so these records remain restricted. A host operator can alter local storage or replace keys. Independent retention of the expected head and a separate signature over the exact export allow later detection of changes to that copy. A later valid checkpoint cannot establish whether earlier history was complete. No claim of tamper-proof storage.

Use the existing tracing ecosystem and one optional nonblocking drain per kernel. No remote egress, collector dependency, disk spool or second global subscriber by default. External instrumentation can consume tracing events under operator control. Keep protected operator metrics separate from tenant inspection. Reject a new guest audit database, raw request logging and implicit grants. The PC-01 probes found the full OpenTelemetry SDK unsuitable for this guest profile. Export beyond the machine requires a separate authenticated collector and qualification.

## Retention and rollback

Retain journal rows for the life of the store, independently of outbox acknowledgement. The API has no purge capability. Ordinary SQL update and delete operations on audit rows are rejected. Schedule capacity monitoring and protect backups. An exhausted store must fail the transaction. Sites requiring time-based purge or legal holds need a reviewed archive policy before adopting this profile. No silent pruning.

For PostgreSQL apply components/providers/postgres/audit-v1.sql as the schema owner to an existing installation and grant its state role SELECT and INSERT on the new table before upgrading. Fresh installations use state-v1.sql. SQLite provisions the additive table transactionally. Stop writers before upgrade or rollback, retain snapshots, audit rows and old components. Disable the viewer and diagnostic drain independently. Rolling back the writer suspends new evidence and requires recording the gap. Never interleave old and new writers for a continuous audit claim.
