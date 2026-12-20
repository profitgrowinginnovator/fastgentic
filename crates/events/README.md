# Operating the business event adapter

Embed Journal in the persistent operator with a preauthenticated deployment identity. Call transfer_local and step for eligible work or Broker::publish and Broker::receive with the same journal and worker. A step processes at most one signed execution transition. Keep calling it while work is eligible. A waiting execution remains available through the existing human delivery contract. The adapter checks a waiting receipt at most once per second per item. Back off on idle or storage contention. Start with one SQLite worker.

For bounded administration run `cargo run --locked -p fastgentic-events -- profile.json batch.json` from a trusted directory. Paths resolve from the working directory. Never accept profiles, paths, batches or identity names from network clients. The batch loads one resident host and prints one JSON result per entry. A failure stops the batch and leaves earlier commits intact.

```json
{
  "tenant":"local", "subscription":"journeys", "identity":"caller",
  "deployment":"deployment.json", "database":"private/events.sqlite",
  "public_key":"<tenant subscription authority Ed25519 public key in lowercase hex>"
}
```

```json
[
  {"op":"install","body":"subscription.json","signature":"plan.sig"},
  {"op":"emit","body":"event.json"},
  {"op":"transfer"},
  {"op":"step"}
]
```

See [the travel plan](tests/travel/subscription.json) and [signed qualification](tests/signed.rs). Supply the SHA-256 digest of the deployed application in the digest field before signing. Sign the domain bytes `fastgentic.subscription.v1`, a zero byte and the exact UTF-8 document. Store the raw 64-byte detached signature separately. Use a strictly increasing revision. Preserve the original bytes for audit.

A structured event looks like this.

```json
{
 "specversion":"1.0","id":"notice-28","subject":"case-28","tenant":"local",
 "source":"urn:operator:rail","type":"travel.disruption",
 "dataschema":"urn:travel:disruption:1","time":"2026-12-20T09:00:00Z",
 "correlation":"journey-28",
 "data":{"reference":"case-28","service":"FG101","request":"Evening","confirmed":true}
}
```

Use named internal identities without bearer credentials. Grant events:consume:NAME and invoke:ROUTE to the plan consumer plus the existing signed application's required permissions. Grant events:emit:NAME or events:schedule:NAME to the configured emitter actor's identity. Supply due_ms as an absolute Unix millisecond for scheduling. For webhook use body and signature with the webhook operation, pin webhook_public_key in the signed plan and sign the unmodified body with the separate fastgentic.webhook.v1 domain followed by a zero byte. No verified HTTP webhook integration existed here. The adapter verifies detached Ed25519 signatures itself. A network endpoint must bound request bytes and call Journal::webhook directly. No public HTTP listener is installed.

Use dead or emissions with after set to zero initially, then the last returned sequence. Pages have up to 32 entries. Grant events:inspect:NAME for inspection, including emission by id. Grant events:replay:NAME separately for replay by id. Only exhausted availability failures are eligible. Check grant, release, policy, storage and effect state first. A terminal execution or bad projection needs explicit reconciliation. To forward an emission run forward with origin and id on the target journal handle. Its plan must use urn:fastgentic:ORIGIN, and its emitter needs events:forward:TARGET and events:inspect:ORIGIN. Persist the cursor only after durable acceptance or a deliberate filter decision. Redelivery returns the same key.

## Optional JetStream

Build with --features jetstream. Provision a tenant account, file stream and durable pull consumer using Journal::binding(). The token is lowercase SHA-256 of tenant, colon and subscription. Names are FG_TOKEN, fg.events.TOKEN and fg_TOKEN respectively. Configure only that subject and exact filter, explicit acks, unlimited redelivery, positive ack wait, 1 to 256 pending acks, bounded file storage and message size. Restrict worker grants to the subject, its stream and consumer INFO, consumer MSG.NEXT, matching ACK and reply inbox as in [the disposable server](tests/support/mod.rs). Use a separate provisioning principal.

Add a broker object with server and token_file to the operator profile. The CLI requires TLS and loads the account token from a private file. The library accepts a preconfigured scoped client. Use publish then receive in place of transfer. A false receive can mean idle or duplicate. Keep business payloads and credentials off subjects and protect the local database. See [recovery and rollback](../../docs/adr/0053-business-events.md).

Run the existing execution scheduler for workflow deadlines and retry timers. The adapter's due_ms controls initial notification only. A journal lease may expire while the kernel still owns a running step. The worker waits without consuming attempts or releasing the ordering key, then rechecks the execution before reclaiming it.
