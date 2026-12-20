# Signed subscriptions and business events

20 December 2026 · Accepted for the local profile

## Decision

Use one native adapter with two notification transports. The existing signed JetStream provider remains responsible for runtime jobs and blobs. It has no durable business subscription or acknowledgement contract. Keep its P3 interface intact. Use the upstream async-nats client in the optional native adapter as qualified in PC-01. No new guest imports or kernel dependency. A CloudEvents 1.0 structured JSON subset uses existing Serde and time parsing to enforce closed fields, bounded data and duplicate-key rejection.

Treat the operator's local journal, trust key, service profiles, batches and deployment as trusted. One journal file per tenant and authority, on a private local volume. Keep a single authoritative file for each subscription. Workers sharing it can use separate connections on the same machine. JetStream distributes opaque notifications to that journal, which must remain available to the consumer. Two independent journal replicas, a network filesystem and cross-region operation are outside this design.

A tenant authority signs the subscription bytes. Deployment administrators grant individual named service identities the necessary scopes. Applications receive mapped fields only. A subscription cannot select an arbitrary network destination, subject or executable. The host rechecks the current identity, policy reference, application digest, contract, route, actor and original input. A newly queued event whose application has been withdrawn fails closed. Retain older signed artifacts and service grants for admitted work unless revoked.

## Failure boundaries

1. SQLite commits admission and the pending notification together. A lost publish reply permits a repeat with the same message ID. After 30 seconds without a receipt the notification becomes eligible for re-publication.
2. Commit the unique inbox row, ready state and audit together before double acknowledgement. Invalid transport payloads are hashed and recorded before termination. Storage errors leave the notification unacknowledged.
3. Claim one item with a 60-second lease and increasing fence. No journal transaction spans a host call. The deterministic execution ID and kernel revision guard survive a lost response or concurrent lease expiry. The existing durable execution, provider transaction and effect ledger govern business writes. An unknown external effect still requires reconciliation.
4. Project the committed successful execution receipt into one follow-up event in the same transaction as the final journal disposition. A crash between the business commit and this transaction recovers through the execution store. This is at-least-once delivery with idempotent processing. There is no distributed transaction with an arbitrary external database. PC-07 owns direct outbox integration for general record mutations.
5. Ordered work follows journal admission sequence for each subscription and scalar key, including scheduled events and human waits. An earlier timer can intentionally block its key. A dead letter releases that key. Once a later item has been claimed the older item cannot be replayed. Repartition with a new subscription and explicit drain. Unordered consumers race for eligible work. Original digest, plan, effect keys and policy are preserved on replay.

## Operations and rollback

Use the [operator guide](../../crates/events/README.md). Back up the journal, application and execution stores, receipts, signed plans and releases at a common quiescent point. Monitor file growth and reserve space. The 4,096 outstanding item bound excludes historical receipts, audit and dead letters. Retain those for replay and reconciliation. Never prune the inbox alone. Use the existing backup controls for sensitive fields. The local audit has update/delete guards and relies on operator filesystem integrity.

Pause ingress, drain the transport or preserve its durable consumer and reconcile pending effects before restoration. Restore the coherent checkpoint with original tenant authority and re-verify receipts. For logical rollback sign the previous settings at a higher revision. To return to the prior host stop workers and retain all event state offline until a compatible adapter is restored. Existing non-event deployments, signed releases and stores require no conversion.
