# From a business rule to a running application

Imagine a supplier asks for a discount. Your team needs the current quote, the policy that applies to it and the right person to approve it. Someone should be able to come back tomorrow and reconstruct the decision.

Fastgentic separates those responsibilities. A flow coordinates the steps. A system of record keeps the facts. A worker can gather evidence. A person approves the exact proposal. The JSON defines their contracts and the signed application runs them.

The excerpts below come from separate examples. Follow the linked files for complete definitions. The published [website demos](../README.md#try-a-demo) use v0.3.1. The worker and work queue examples use this source tree and its matching components.

## Describe the outcome

A flow declares fields, inputs, steps and outputs. A step can reject invalid data, call another capability, wait for a response or choose a branch. In the [discount flow](../crates/compiler/tests/work/discount.json), the final branch checks the returned choice before setting a release flag.

```json
{
  "op": "branch",
  "field": "result",
  "equals": "approve",
  "yes": [{ "op": "set", "into": "released", "value": true }],
  "no": [{ "op": "set", "into": "released", "value": false }]
}
```

A release flag is a decision. Sending the revised quote is a separate operation with its own permission and receipt. If delivery becomes uncertain, reconcile it before another attempt.

## Model your own records

The [stock example](../crates/compiler/tests/records/stock.json) defines two related entities. Here is the item definition.

```json
{
  "fields": {
    "supplier": "text",
    "sku": "text",
    "price": "integer",
    "units": "integer"
  },
  "invariant": "units >= 0 && units <= 100 && price >= 0",
  "references": { "supplier": "supplier" },
  "unique": ["sku"],
  "indexes": ["supplier"]
}
```

A supplier must exist before a new item can reference it. Invalid quantities and duplicate SKUs fail at the record boundary. A search can expose a narrower projection than a write operation. Keep the data in the provider and version the schema in JSON. [Explore record operations](tutorials/system-of-record.md).

## Give a worker one job

The [warehouse worker](../examples/workers/application.json) uses a named model profile. Its stock lookup lets the caller vary the search while the approved supplier stays fixed. This is the tool definition.

```json
{
  "target": "inventory",
  "contract": "local.inventory@1",
  "effects": "read-only",
  "arguments": {},
  "input": { "offset": 0, "vendor": "s" },
  "parameters": {
    "query": { "type": "text", "max_bytes": 32, "destination": "search" }
  }
}
```

The worker takes the authoritative value from the record result. A model can explain the result but cannot change the supplier, broaden access or alter the recorded value. The worker also limits turns, tool calls and output tokens. [Build the worker](../examples/workers/README.md).

A **decision model** answers a versioned question such as which team should handle a ticket. A [deterministic triage flow](../crates/provider-contracts/tests/support/triage.json) calls the same decision contract a worker can call. A low-confidence answer can pause for human review. Local Ollama structured output has no trusted probability. A threshold that requires one leads to abstention. Rig's Jev integration has contract-fixture coverage. Live Jev requires separate provider access. [Decision model design](adr/0058-decision-models.md).

## Ground answers in evidence

Retrieval-augmented generation (RAG) gives a model a small, permitted set of sources. The [invoice application](../examples/invoice/application-ai.json) declares a knowledge capability with this configuration.

```json
{
  "index": "policy-index",
  "contract": "local.policy-index@1",
  "top_k": 2
}
```

The search returns up to two permitted citations. The assessment reads the cited versions again before disclosing its answer. When a document changes or access is revoked, stale evidence cannot justify a new decision. [Try policy retrieval](tutorials/knowledge-rag.md).

## Put the decision in the right inbox

The [sale review](../crates/compiler/tests/work/sale.json) requires two reviewers. The [discount review](../crates/compiler/tests/work/discount.json) needs one. Its queue policy includes these fields.

```json
{
  "queue": "discount",
  "role": "lead",
  "skill": "pricing",
  "quorum": 1,
  "escalation_role": "manager",
  "due_ms": 3600000,
  "timeout_ms": 7200000
}
```

After one hour the task escalates. After two hours it expires. The requester cannot vote. If terms change, the old approval cannot release the new proposal. The shared [inbox](evidence/pc09/screens/inbox-1440-light.png) presents the available actions and records the outcome against the version reviewed. See [queue configuration](../HUMAN_WORK.md#authoring-a-shared-queue) for grants and current document limits.

## Start on a schedule

A Friday schedule can start a replenishment flow, ask an agent to review shortages, publish a weekly event or create a purchasing task. Only an authorized reviewer can decide the task.

Add a [schedule](../schemas/schedule.schema.json) to a signed subscription. Choose a one-time RFC 3339 timestamp or repeat every minute, hour, day, week, month or year. The [weekly replenishment schedule](../crates/events/tests/schedules/weekly.json) starts the `replenish` flow every Friday at 09:00 London time, including after clock changes.

```json
{
  "type": "every",
  "unit": "week",
  "interval": 1,
  "anchor": "2027-01-08T09:00:00Z",
  "zone": "Europe/London"
}
```

Start from the [four target examples](../crates/events/tests/schedules) and [operator guide](../crates/events/README.md#workspace-profile). The shared schedule board shows upcoming runs and receipts. Operators can pause, resume or cancel future runs. Changes to the schedule itself require a newly signed revision.

## Ship a definition you can recover

Run the [first application](../README.md#build-your-first-application) to generate a project and a local development key. From that project you can verify a build and recover its canonical definition.

```sh
fastgentic build application.json -o application.wasm
fastgentic inspect application.wasm
fastgentic export application.wasm -o recovered.json
fastgentic validate recovered.json
```

Review the JSON changes, then build and sign a new version. Preserve the original artifact, release envelopes and trust configuration for active executions. Export recovers application logic. Back up business records, execution journals and private configuration separately.
