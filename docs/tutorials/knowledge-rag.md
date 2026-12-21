# Tutorial: add permitted knowledge retrieval

Start with the [JSON for a policy search](../application-blueprint.md#ground-answers-in-evidence), then follow the example below to see what happens when the evidence changes.

Retrieval is a capability with its own provider contract, ACL and document
versions. The invoice worker uses policy cards as synthetic finance knowledge;
retrieved text is evidence, not authority to grant a payment or permission.

## Trace an answer to a source

[Build the document collection](../../examples/knowledge/README.md) to see
how a search result points to a specific PDF page, text range or JSON field.
The [labelled examples](../../examples/knowledge/corpus.json) include a
changed warranty. Compare the source hash, version and locator before and
after the change. The old version should no longer justify an answer.

## Use the composed invoice fixture

The source preparation below builds the invoice application with its policy
index and local model profile. Complete the [agent prerequisites](agentic-worker.md#prerequisites)
and build the signed Invoice-AI fixture as shown there. Then prepare a fresh project.

```sh
node examples/prepare.mjs invoice-ai target/invoice-rag-tutorial
```

Inspect the declarative retrieval wiring and the synthetic cards:

```sh
rg -n 'fastgentic\.knowledge@1|policy-index|top_k|document:finance' \
  examples/invoice/application-ai.json
ls examples/invoice/knowledge/policy-cards.json
```

Run the printed service command in terminal 1 and invoke from terminal 2:

```sh
cd target/invoice-rag-tutorial
fastgentic invoke invoice.assess --input input.json
```

The result includes the configured policy decision and retrieval evidence when
the local index/model profile is available. The index is seeded from the
checked-in cards by the preparation workflow; it is not a public knowledge
base.

## Change the evidence

In a disposable source checkout edit the text of one synthetic card, then
prepare a new project. Preparation seeds a fresh index from the JSON cards.
Compare the returned policy reference and decision across the two sessions.
Changing the embedding identity requires a separate index. See the
[embedding guide](../demos/rig-embeddings.md).

## Security and recovery

ACL filtering happens before retrieval results are disclosed to the worker or
client. Do not put secrets or private customer documents in the checked-in
cards. If preparation or model access fails, fix the named profile/endpoint
and start a new disposable directory; do not weaken grants. Resume a durable
execution with its original application and provider pins after a restart.

This tutorial uses synthetic policy cards and a configured local provider. It
does not claim live enterprise search, a hosted model, or legal/financial
advice.
