# The Willow Avenue sale

Sarah wants to buy 18 Willow Avenue. James wants to sell it. The survey finds moisture staining, the extension paperwork is missing, and somebody emails replacement payment details. The estate agent has a simple question. Can I hand over the keys?

All names, amounts, documents and procedures in this example are fictional. A Fastgentic worker can propose a change, draft a clause or retrieve a document. The buyer and seller decide the price. Their conveyancers authorise exchange. The settlement application decides when the keys can be released.

## Try the buyer's funding check

Use the candidate CLI with the bundled buyer-firm example. The short walkthrough creates a private project, proposes a £615,000 price and shows why the original funding evidence no longer balances that revision. [Run the funding example](buyerfunding/README.md)

## Try the five-role intake workspace

The PR-18 candidate lets an estate agent record the initial offer in a browser. Buyers, sellers and conveyancers can sign in separately to retrieve the shared case record. [Open the local workspace](portal/README.md)

## Run the multi-firm qualification from source

Use the Apple Silicon development setup in the example catalogue, Node 24, Ollama and a CLI bundle from this branch with the buyerfunding template. The build commands use the pinned compiler, WAC and WASI SDK. The qualification runs Gemma locally against synthetic case documents over private loopback services. Keep the fixture ports free. [Development setup](../README.md)

```sh
bash examples/toolchain.sh
node examples/build.mjs invoice-ai
node examples/build.mjs conveyancing
node examples/build.mjs travel
node examples/build.mjs parallel
node examples/build.mjs advisory
node examples/models.mjs both
node examples/conveyancing/journey.mjs willow-run both
```

The last command creates a new output directory. Choose `baseline` to exercise the £625,000 offer or `revised` to exercise the £615,000 proposal. The directory holds the generated drafts, firm projections and execution logs. Each scenario uses its own private coordinator and buyer-firm store. The qualification harness supplies the fictional human decisions. No money changes hands.

## Follow the records

| Participant | Action and evidence |
| --- | --- |
| Buyer and seller | Sign case instructions using separate keys. For the revised offer, each signs an exact price, revision and outstanding execution subscription. |
| Buyer firm | Check mortgage, savings and gift in integer pence. Flag the certificate, covenant and gift review even if the model misses a finding. Claim a legal task, delegate cancellable research and bind the peer review to two DOCX hashes. |
| Seller firm | Load search and contract sources in separate durable children. Answer an enquiry, authorise the response, reopen it with a reason and provide the evidence. |
| Both conveyancers | Sign the fixed date, all settlement amounts, case revision and firm evidence. A signature for an earlier dossier cannot authorise the new one. |
| Completion coordinator | Require the due-date event, confirmation of funds and independent verification for every payment-change alert. Replay the key-release action and inspect the business-effect count. |
| Registrar | Record the simulated registration in a separate execution. The controlling case checks the registered revision before returning. |

The local operator owns deployment manifests, private test keys, named SQL statements, the scheduler and the fixture input directories. Firm stores and document grants are separate. The test runner carries explicit projections between firms. An assistant's output stays a draft. Citation checks verify provenance; human reviewers still assess whether the text is supported. The example includes neither a production identity service nor a real payment or registration service.

Run `node examples/conveyancing/knowledge/evaluate.mjs` for the seeded and holdout evaluation. Run `node examples/conveyancing/coordinator/withdrawal-check.mjs` to withdraw during consent, or `node examples/conveyancing/coordinator/settlement-check.mjs --exception` to try withdrawal after exchange. [Execution evidence and limitations](../../docs/evidence/PR-17.md)

## Operation and event contracts

The application JSON defines exports. Each record definition declares the exact input types, output fields and permitted statements. The bindings in the linked runner assign operations to test identities. The case identifier is a correlation value. It grants no access.

| Caller | Supported operations | Contract source |
| --- | --- | --- |
| Buyer, seller and estate agent | Create a case, sign an instruction and date range, accept or decline the exact price revision, inspect shared milestones and release keys | [Coordinator definition](coordinator/application.json), [signed participant messages](coordinator/session.mjs) |
| Buyer-firm staff | Propose a price, calculate funding, retrieve a finding and inspect revision-specific readiness. Finance confirms money sources. A specialist disposes of the gifted-deposit finding. | [Buyer record definition](buyerfunding/application.json), [firm grants](buyerfunding/firm.mjs) |
| Reviewer and peer | Claim, save a draft, obtain delegated research, import a tracked-change version and countersign | [Signed legal review](buyerlegal/check.mjs) |
| Seller, seller conveyancer and buyer-firm inbox | Start an asynchronous search, retrieve authorised evidence, upload immutable document versions, answer and authorise an enquiry, reopen or accept it | [Seller workflows](sellerfirm/application.json), [record commands](sellerfirm/records.json), [signed enquiry](sellerfirm/inbox.mjs) |
| Conveyancers, settlement, scheduler and registrar | Inspect blockers, select an agreed date, reconcile funds, attest, exchange, record a hold or verification, confirm completion and acknowledge registration | [Coordinator records](coordinator/records.json), [legal signature format](coordinator/legal-authority.mjs) |
| Advisory workers | Answer from exact document versions and return a draft with citations. Negotiation has an allowlist of responses. | [Buyer workers](knowledge/buyer-firm.json), [seller workers](knowledge/seller-firm.json) |

For PR-18, use the actor's authorised operations and render their results. For PR-19, the buyer-firm proposal and enquiry envelopes bind an audience, case and payload before local delivery. Legal decisions additionally bind the revision, date and settlement dossier. Preserve these checks when adding a network transport. [Offer envelope](coordinator/proposal.mjs) · [Enquiry envelope](sellerfirm/inbox.mjs)

Each run creates new version-1 fixture stores from the checked-in SQL. A fresh output directory resets the scenario. Existing operator databases are never migrated by this walkthrough. The simulation clock uses numbered days for settlement. Runtime expiry and signed request deadlines use real time. A provider timeout or unrecognised external effect requires reconciliation before progressing.
