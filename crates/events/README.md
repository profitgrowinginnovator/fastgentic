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

### Inspect local deliveries

A trusted operator can inspect a single subscription using its existing `events:inspect:NAME` grant. Use a local profile without a broker when disconnected. The following batch reads admissions on 1 January 2026 UTC.

```json
[{"op":"deliveries","from_ms":1767225600000,"until_ms":1767312000000}]
```

Choose a half-open window of at most 14 days in Unix milliseconds. Each page contains up to 32 rows ordered by admission time and receipt. For the next page keep the window fixed and set `after` to the last receipt. For a reproducible walk use an upper bound in the past. State and failure counts are current at each read. The operator can correlate a receipt with dead letters or emissions, measure waiting time from creation, and distinguish pending, retrying and terminal work. Due time is a delivery deadline or lease time, not an application SLA. Do not treat page totals as fleet metrics.

Rows contain only receipt, subscription pin, creation and due times, state and failure count. A cursor outside the selected subscription or time window is invalid. Each read rechecks access. Successful inspections and authorization failures for schedule controls and replay leave hashed request references in the journal audit. No event body, ordering key or credential appears in these audit entries.

For a consistent count across pages, use the same grant and time window with a single summary query.

```json
[{"op":"delivery_summary","from_ms":1767225600000,"until_ms":1767312000000}]
```

The result includes `observed_ms`, `pending`, `done`, `dead`, `retrying` and `oldest_pending_age_ms`. Pending includes all nonterminal states, even scheduled deliveries. Retrying counts the subset with a recorded failure. Age measures time since admission, clamped to zero for clock skew. Age is null when no pending work exists. The query reads a single snapshot and rejects more than 4,096 admissions. Narrow the interval or inspect individual pages if that happens. These counters cover one subscription and the specified admission interval. They cannot establish a human workflow SLA.

Use dead or emissions with after set to zero initially, then the last returned sequence. Pages have up to 32 entries. Grant events:inspect:NAME for inspection, including emission by id. Grant events:replay:NAME separately for replay by id. Only exhausted availability failures are eligible. Check grant, release, policy, storage and effect state first. A terminal execution or bad projection needs explicit reconciliation. To forward an emission run forward with origin and id on the target journal handle. Its plan must use urn:fastgentic:ORIGIN, and its emitter needs events:forward:TARGET and events:inspect:ORIGIN. Persist the cursor only after durable acceptance or a deliberate filter decision. Redelivery returns the same key.

## Optional JetStream

Build with --features jetstream. Provision a tenant account, file stream and durable pull consumer using Journal::binding(). The token is lowercase SHA-256 of tenant, colon and subscription. Names are FG_TOKEN, fg.events.TOKEN and fg_TOKEN respectively. Configure only that subject and exact filter, explicit acks, unlimited redelivery, positive ack wait, 1 to 256 pending acks, bounded file storage and message size. Restrict worker grants to the subject, its stream and consumer INFO, consumer MSG.NEXT, matching ACK and reply inbox as in [the disposable server](tests/support/mod.rs). Use a separate provisioning principal.

Add a broker object with server and token_file to the operator profile. The CLI requires TLS and loads the account token from a private file. The library accepts a preconfigured scoped client. Use publish then receive in place of transfer. A false receive can mean idle or duplicate. Keep business payloads and credentials off subjects and protect the local database. See [recovery and rollback](../../docs/adr/0053-business-events.md).

Run the existing execution scheduler for workflow deadlines and retry timers. The adapter's due_ms controls initial notification only. A journal lease may expire while the kernel still owns a running step. The worker waits without consuming attempts or releasing the ordering key, then rechecks the execution before reclaiming it.

## Signed calendars

A subscription may carry a [version 1 schedule](../../schemas/schedule.schema.json) alongside its signed release digest. Pick a [flow](tests/schedules/flow.json), [agentic worker](tests/schedules/agentic_worker.json), [business event](tests/schedules/business_event.json) or [human work](tests/schedules/human_work.json) as the target. Each file contains the value of the subscription's `schedule` property. Sign the complete plan as above. A schedule uses its subscription name as its stable ID, its subscription revision for updates and a dedicated subscription without external webhook or emit access.

The reference must equal the subscribed capability, or the event kind for a business event. Scheduled business events require a signed flow consumer. Select the explicit agentic worker target for a worker so a refusal or pending approval cannot publish a success event. The operator binds the declared kind to the reviewed release using the separate `events:target:<kind>:<reference>` scope. A human-work subscription must select a work-creation capability, with only the creation grants in its consumer identity. Do not grant the scheduler reviewer permissions. Input must satisfy the signed field map, filter and projection. Supply only public scalar parameters or opaque references. Mutable records, provider credentials and private document content belong outside the plan.

1. Install the signed subscription. The calendar and release pin change atomically. A higher revision replaces future triggers. Existing deliveries retain the original plan, digest and execution key.
2. Call `{"op":"tick"}` on a regular cadence under the configured emitter with both `events:schedule:<subscription>` and the matching target scope. Each tick admits at most one occurrence. Transfer and step as above. The worker rechecks the tenant, consumer grant, route, policy and digest. The occurrence key binds the tenant, ID, revision and scheduled instant. Outbox insertion and calendar advance commit together. On restart use the same database.
3. Use `{"op":"schedule_status"}` with inspection access, then submit e.g. `{"op":"control_schedule","revision":1,"generation":1,"control":"pause"}` as the emitter. Refresh the generation after every change. Pause retains the next run, resume applies the missed-run rule, and cancel permanently closes future runs of this revision. Previously dispatched work continues. An initially disabled schedule starts paused.
4. A single pending occurrence blocks overlapping runs across revisions. Uncertain deliveries that exhaust retries block new work pending reconciliation through the same audited replay and execution key. A rejected worker result is terminal and cannot emit a success event. A human request remains pending until the work provider resolves it.

Times require an explicit RFC 3339 offset, millisecond precision or coarser and a year of 1970 or later. The UTC instant must be at or after the Unix epoch. Scheduled subscription revisions range from 1 through 9007199254740991 so that browser controls can submit the exact revision. Recurring anchors must agree with the IANA zone. Minutes and hours measure elapsed time. Days, weeks, months and years use local calendar time from the original anchor. Gaps shift forward by the gap length, folds use the earlier occurrence, short months clamp to the last day and leap-day schedules return to 29 February when available. For example, 31 January leads to 28 February in 2027 and then 31 March. A skipped occurrence is at least 60 seconds late. With `coalesce` one overdue occurrence runs with the oldest pending instant. Both policies advance to the first future instant without a replay loop.

## Workspace profile

A trusted SDK profile using `workspace_deployment` can declare a schedule board. The journal must already exist inside the profile directory and match the tenant and subscription authority. The following example omits the optional runner so it only supervises an externally driven journal.

```json
{
  "schedules": {
    "tenant": "acme",
    "database": "events.sqlite",
    "public_key": "<subscription signing public key in hex>",
    "labels": {"invoice-import": "Import invoices"},
    "layout": ["chart", "records"]
  }
}
```

Set `runner` to the operator-bound service identity for local automatic delivery. This also requires `events:transfer:<subscription>` and `events:step:<subscription>` for each configured subscription. The resident gateway uses a single loop for these bindings. Do not enable local transfer on a broker-operated journal. The inspector authenticates separately, and sees only subscriptions allowed by `events:inspect:<subscription>`. The board accepts up to 32 bindings. The SDK uses POST /schedules with a versioned response, the last 14 UTC dates and up to 20 audit entries per subscription. Set `schedules` on FastgenticWebchat and include the standard webchat stylesheet. To change the order or hide the chart, use the layout array. Creation and revision require new signed plans. Browser controls can pause, resume or cancel an authorized schedule.


The shared embedded workspace reads `"schedules": true` from its JSON bindings. Omit the flag to hide the board. The JavaScript bundle stays identical. Visibility grants no authority over the journal. The service profile still controls the allowed schedules and identities. With a local runner configured, a failed workspace load stops startup before the service advertises a URL.

### Health, freshness and service levels

Give each producer a dedicated signed subscription with the schema
`urn:fastgentic:observation:1`. Use one of `release.health`, `worker.health`,
`evaluation.result`, `index.refresh` and `sla.result` for its event type.
Pin the producer, consumer, tenant and release through the standard plan.
Admit events through authenticated emission or the signed webhook.
Declare exactly these data fields.

| Field | Type | Meaning |
|---|---|---|
| resource_sha256 | text | Lowercase digest of the measured release, worker, evaluation, index snapshot or service policy |
| successful | boolean | Result supplied by the authorized producer |
| measured_ms | integer | Positive measurement time in UTC milliseconds, no later than journal admission |

Use `events:inspect:<subscription>` for each page, with a freshness budget
between one millisecond and 14 days. Use the last delivery receipt as
`after` with the same admission window. The query rechecks the pinned plan
and returns up to 32 results with age, stale flag, subscription digest,
delivery status, resource digest and a tenant-specific hash of the
correlation ID. It omits the original subject, correlation and event body.

```json
[{"op":"health","from_ms":1767225600000,"until_ms":1767312000000,"max_age_ms":60000}]
```

A stale success or an empty page provides no evidence of current health.
Compare the oldest pending age in `delivery_summary` to the queue's service
level separately. These observations describe what the producer reported.
Platform counters and process-wide access stay separate. Recovery uses
the local journal during a telemetry outage.
