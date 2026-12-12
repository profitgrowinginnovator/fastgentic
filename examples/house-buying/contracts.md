# House Buying component contracts

These signed application components support the [House Buying demo](README.md). The regression runners exercise individual workflows; the full website is the primary visitor experience.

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
