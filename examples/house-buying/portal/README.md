# Willow Avenue workspaces

### Open a private visitor workspace

From the checkout, install the pinned SDK dependencies and prepare the PR-17 example assets and local model cache described in the [conveyancing quickstart](../README.md). Put the candidate public CLI on PATH. Each visitor needs their own new directory.

```sh
npm ci --prefix sdk
npm run build --prefix sdk
node examples/house-buying/portal/workbench.mjs prepare willow-visitor
node willow-visitor/serve.mjs
```

Preparation builds the signed profiles, seeds the estate firm's fictional listings, creates separate credentials, pairs the firms' public verification keys and bundles the browser assets. Subsequent starts reuse the same directory. The standalone launcher needs Node 24 and the matching public CLI on PATH. It prints a loopback address for each workspace. Use the navigation links to change workspaces and the credential file for the relevant role under that workspace's private `credentials` directory. The buyer's credential for the shared sale has no authority in the seller firm.

For model-backed advice and contract review, stop the standalone gateways and use `node examples/house-buying/portal/workbench.mjs serve willow-visitor --models` from the checkout. This starts the two locally provisioned model services and the same gateways. Stop with Ctrl-C. Start another isolated visitor with a new directory.

In **Estate portfolio**, sign in as the estate agent, select a listing stage and choose **Search portfolio**. Try sorting by intake price or changing pages. These are records in the estate firm's sales book. **Sale and dates** shows the coordinator's current agreed price and progress on Willow Avenue.

### Open just the shared sale

Use the candidate CLI on this branch and the PR-17 compiled example assets. This local profile opens one private case workspace. Every participant authenticates separately. Only the estate agent can record the initial offer.

From the checkout with Node 24 and the candidate CLI on PATH:

```sh
npm ci --prefix sdk
npm run build --prefix sdk
node examples/house-buying/portal/prepare.mjs willow-private
node examples/house-buying/portal/build.mjs willow-private/web
fastgentic sdk serve willow-private/coordinator --port 49418 --web-assets willow-private/web --principal-digests willow-private/principal-digests.json --token-file willow-private/operator.token
```

Open the printed loopback URL. Use the credential in `willow-private/credentials/estate_agent` and record the offer. In a separate browser context, sign in with the buyer credential and refresh the case. The same procedure works for the seller and both conveyancers. Sign out to revoke the current short-lived access token and clear the view. The operator token is for local administration. Keep the workspace directory private.

Ctrl-C stops the gateway. Reuse the same directory and serve command to reopen the signed deployment and its business records. A separate visitor needs a separately prepared directory and port. [PR-17 build prerequisites](../README.md)

The browser qualification starts and stops its own gateway. After building the SDK and web assets, run `node examples/house-buying/portal/browser-check.mjs willow-private`. Install the pinned Playwright Chromium with `sdk/node_modules/.bin/playwright install chromium` or set `PLAYWRIGHT_CHANNEL=chrome` to use installed Google Chrome.

### Work through a private seller enquiry

Use the review receipt created by the local conveyancing demo. The setup imports its enquiry into a newly signed private seller workspace. In these commands replace REVIEW.json with the local path to that receipt.

```sh
node examples/house-buying/portal/seller-prepare.mjs willow-seller REVIEW.json
node examples/house-buying/portal/build.mjs willow-seller/web
fastgentic sdk serve willow-seller/sellerfirm --port 49419 --web-assets willow-seller/web --principal-digests willow-seller/principal-digests.json --token-file willow-seller/operator.token
```

Use separate browser sessions for the credentials under `willow-seller/credentials`. As the seller, refresh the enquiry, choose `examples/house-buying/knowledge/documents/certificate.md`, enter a note and submit. As the seller’s conveyancer, refresh, open the certificate and authorise the response. As the buyer’s conveyancer, refresh and accept or reopen the enquiry. Each action uses the signed seller application. This local buyer-firm inbox exposes authorised responses and closed enquiries.

For an automated run, use a fresh prepared seller workspace and run `node examples/house-buying/portal/seller-browser-check.mjs willow-seller` after building its web assets. The test uses one fictional certificate and checks the persisted business record independently.

### Compare the accepted offer with the survey proposal

The private buyer-firm ledger starts with an accepted £625,000 offer. The buyer can inspect its funding. The conveyancer can also record a revised price after the survey.

```sh
node examples/build.mjs audited-workforce
node examples/house-buying/portal/funding-prepare.mjs willow-funding
node examples/house-buying/portal/build.mjs willow-funding/web
fastgentic sdk serve willow-funding/buyerfunding --port 49420 --web-assets willow-funding/web --principal-digests willow-funding/principal-digests.json --token-file willow-funding/operator.token
```

Sign in with the credential from `willow-funding/credentials/buyer_firm`, select **Read accepted offer**, enter **615000** and submit the proposal. Sign in as the buyer in a second browser and select **Read survey proposal**. The proposed price needs fresh funding confirmation. **Read accepted offer** continues to show the original price until the signed coordinator completes the agreement. In the bundled visitor, both signatures trigger delivery of the accepted revision to buyer funding.

For the automated two-session and restart check, prepare a fresh directory, build the web assets and run `node examples/house-buying/portal/funding-browser-check.mjs willow-funding`.

In the buyer funding workspace, open the accepted offer as the buyer and submit `examples/house-buying/knowledge/documents/gift.md` under **Gifted deposit evidence**. Open the accepted offer as the buyer’s conveyancer and choose **Read submitted declaration**. Only the supplied synthetic file is accepted. The funding browser check exercises both roles, including a rejected upload.

With the buyer funding and seller enquiry directories prepared and their gateways stopped, run `node examples/house-buying/portal/firm-isolation-check.mjs willow-funding willow-seller` to exercise credential and token isolation in both directions.

### Claim and resume the gift review

Submitting the valid declaration also offers a review to the buyer firm for 24 hours. In the conveyancer’s browser, select **Refresh gift inbox**, then **Claim declaration review**. Open the review notes, enter a finding and save. After restarting the gateway, sign back in, refresh the inbox and open the same review to resume from the saved text. The buyer has no workforce inbox. Repeating a completed upload returns the existing task reference.

The signed local workforce profile and schema come from the PR-09 assets and repository. The private workspace keeps its workforce directory with its funding database. The browser check requires a freshly prepared directory because it asserts the initial claim and draft revisions.

### Research a contract clause as the assigned reviewer

Use the local PR-17 model cache and the audited workforce profile. Prepare a fresh buyer-legal workspace, then start the gateway:

```sh
node examples/build.mjs audited-workforce
node examples/house-buying/portal/legal-prepare.mjs willow-legal
node examples/house-buying/portal/build.mjs willow-legal/web
fastgentic sdk serve willow-legal/buyerlegal --port 49421 --web-assets willow-legal/web --principal-digests willow-legal/principal-digests.json --token-file willow-legal/operator.token
```

For the interactive demo, run Ollama on the loopback address authorised in the signed profile. From the repository root in another terminal:

```sh
OLLAMA_HOST=127.0.0.1:49273 OLLAMA_NO_CLOUD=1 OLLAMA_MODELS="${FASTGENTIC_EXAMPLE_ASSETS:-$PWD/target}/pr-07/embedding-models" ollama serve
```

Open the gateway URL. The operator credential in `willow-legal/operator.token` can select `examples/house-buying/buyerlegal/documents/original.docx` and **Open contract review**. Use a separate browser session and the credential in `willow-legal/credentials/reviewer` to refresh the inbox and claim that task. Choose **Research inspection period**. **Cancel research** cancels that delegation. **Collect research** runs the local model and attaches the result to the claimed task. The case stays open for human review.

To reproduce the browser test, use a freshly prepared directory with its web assets built, stop any gateway and model started for this example, and run `node examples/house-buying/portal/legal-browser-check.mjs willow-legal`. The test starts its own local model and gateway.

After claiming the review, select **Retrieve original contract**, then **Download verified DOCX** to open the document in Word or LibreOffice. The workspace checks the current assignment, task revision and original digest before returning bytes. The browser also checks the digest before offering the download.

To demonstrate the return from the external editor, choose `examples/house-buying/buyerlegal/documents/reviewed.docx` under **Editor-verified contract** and select **Attach verified revision**. This is the actual Writer-reviewed fixture with tracked deletion and insertion. The signed provider checks the uploaded bytes against the read-only case editor report and its two document hashes. An independently edited file needs its own trusted editor attestation; this workspace ships one attested revision. Attachment records version lineage. Human submission and peer approval are separate actions.

Enter the review findings and choose **Submit for peer review**. Open a separate browser profile with the credential in `willow-legal/credentials/peer`. Choose **Refresh peer inbox**, **Inspect submitted contract**, then **Download submitted DOCX**. Inspect the changes before selecting **Countersign contract**. The peer receives access only to submitted work matching their firm, case clearance and qualifications.

The case operator’s original execution waits for a notification. To exercise the separate notification identity, open another browser profile with `willow-legal/credentials/notify`. Copy the execution receipt and waiting revision from the case operator’s screen, then select **Deliver notification**. Return to the operator’s screen and choose **Collect review outcome**. The signed application reads the saved findings, document version and both signatories. Replaying the same notification carries the same event ID.

### Send the proposed price for both clients’ signatures

Prepare the coordinator and buyer-funding workspaces as above, and record the accepted offer in the coordinator. In the buyer-funding workspace, the buyer’s conveyancer can propose a new price after the survey. Copy the **Buyer-firm proposal execution** shown on that screen.

Pair the two private example deployments once. Substitute your workspace paths and paste the proposal execution when prompted.

```sh
node examples/house-buying/portal/proposal-transfer.mjs pair willow-funding/buyerfunding willow-private/coordinator
read -r proposal_execution
node examples/house-buying/portal/proposal-transfer.mjs send willow-funding/buyerfunding willow-private/coordinator "$proposal_execution"
node examples/house-buying/portal/offer-worker.mjs willow-private/coordinator --open
```

The transfer verifies the buyer-firm execution, its actor and the current business record. Only a signed proposal goes to the coordinator. Pairing stores the private transfer key in the buyer firm’s workspace and installs its public verification key at the coordinator. Repeating a transfer is safe. The worker prints the agreement execution ID. To reconnect a worker after a restart, pass that ID in place of `--open`.

Use independent browser profiles for the buyer and seller at the coordinator gateway. Sign in with the corresponding role credential, refresh the case, then select **Check proposed price**. Read the amount and revision. Choose the matching `buyer.pk8` or `seller.pk8` file from the coordinator workspace’s private `credentials` directory. Choose **Sign acceptance** or **Sign rejection**. The browser sends the signed instruction and keeps the private key local. **Check instruction delivery** reads the dispatcher’s receipt. After the buyer accepts, the seller receives an independent request. Either rejection ends that agreement attempt. After both accept, **Refresh case** shows the new agreed price. These local keys belong to the synthetic demo participants.

### Record key handover

Once simulated settlement completes, the estate agent can refresh the coordinator case, enter the handover reference and select **Record key handover**. The signed application checks the accepted revision and completion record. Buyers and sellers can refresh the shared case to see the handover status.

The settlement qualification accepts `--browser-evidence NEW_DIRECTORY` after its normal arguments. With a retained PR-17 proof directory and the `revised` scenario, it exercises price instructions and key handover through separate authenticated Chrome sessions. Screenshots go into the specified directory. The remaining case steps run through the signed PR-17 qualification driver.

### Ask a question and open its sources

The buyer-firm advice profile uses the PR-17 synthetic document index and local Gemma model. From the repository root, prepare a fresh directory, then build the web assets.

```sh
node examples/build.mjs advisory
node examples/house-buying/knowledge/advice-check.mjs --prepare-portal willow-advice buyer-firm
node examples/house-buying/portal/build.mjs willow-advice/web
```

For interactive use, start the local model at the address allowed by this profile and run the gateway in another terminal.

```sh
OLLAMA_HOST=127.0.0.1:49328 OLLAMA_NO_CLOUD=1 OLLAMA_MODELS="${FASTGENTIC_EXAMPLE_ASSETS:-$PWD/target}/pr-07/embedding-models" ollama serve
```

```sh
fastgentic sdk serve willow-advice/buyer-firm --port 49424 --web-assets willow-advice/web --principal-digests willow-advice/principal-digests.json --token-file willow-advice/operator.token
```

Use the `buyer` or `buyer_firm` credential from `willow-advice/credentials`. Ask about mortgage funding as the buyer or select **Review deposit evidence** as the conveyancer. Select a source and version under the draft response to read the authorised passage. To reproduce the automated check, stop the interactive gateway and model first, then run `node examples/house-buying/portal/advice-browser-check.mjs willow-advice`.

### Agree a completion date

Once both clients have given their availability and accepted the current offer, sign into the coordinator as the buyer or seller. Select **Refresh case**, then **Refresh completion dates**. Enter a case day within your recorded availability and choose **Propose completion day**. Each party can revise their suggestion until the two days match. Both conveyancers can refresh the dates to see the agreement. The coordinator records the agreed day against the accepted offer revision.

For the short browser qualification, prepare a fresh coordinator directory and build its web assets as in the intake walkthrough. Run `node examples/house-buying/portal/date-integration-check.mjs willow-private willow-date-screenshots`. It records synthetic signed availability, attempts an early agreement, then uses independent buyer, seller and conveyancer browser sessions. It requires no model server.

### Send a countersigned question to the seller firm

In the buyer-legal workspace, enter the request for the extension certificate under **Enquiry for the seller firm** before submitting the reviewed document. The independent reviewer sees the question alongside the findings and redlined document before countersigning. After the case operator collects the completed execution, use its original review execution ID for the handoff.

```sh
node examples/house-buying/portal/seller-prepare.mjs willow-seller-live --await-review
node examples/house-buying/portal/build.mjs willow-seller-live/web
node examples/house-buying/portal/enquiry-transfer.mjs pair willow-legal/buyerlegal willow-seller-live/sellerfirm
read -r review_execution
node examples/house-buying/portal/enquiry-transfer.mjs send willow-legal/buyerlegal willow-seller-live/sellerfirm "$review_execution"
fastgentic sdk serve willow-seller-live/sellerfirm --port 49419 --web-assets willow-seller-live/web --principal-digests willow-seller-live/principal-digests.json --token-file willow-seller-live/operator.token
```

The six-workspace visitor launcher pairs the firms during preparation and delivers a completed, countersigned certificate enquiry automatically. After the case operator collects the outcome, refresh the seller enquiry inbox. The standalone commands above remain available for separately prepared workspaces.

Pairing is a local operator action and keeps the signing key in the buyer firm's directory. The seller receives the approved certificate question and its task reference. Repeating the same valid handoff reuses the enquiry. The buyer firm's private findings, research and contract files stay in its own workspace.

### Review and sign exchange authority

Once the simulated settlement clerk has reconciled the ledger and the clients have agreed a date, the operator prepares a request separately for each firm. Use the SHA-256 from that firm's verified case evidence for the accepted revision. In these commands `ROLE` is `buyer` or `seller`, and `REVISION` is the accepted offer revision.

```sh
node examples/house-buying/portal/exchange-authority.mjs request willow-private/coordinator ROLE REVISION FIRM_EVIDENCE_SHA256 request.json
```

Give the request to the intended conveyancer. In their authenticated coordinator workspace, select **Refresh case** and **Refresh completion dates**. Open the request using **Inspect approval request**, verify the case, revision, day and dossier digest, and select the corresponding `buyer-lawyer.pk8` or `seller-lawyer.pk8` from their private demo credentials. Choose **Sign exchange authority** and **Download signed authority**. Return the signed JSON to the local operator within five minutes.

```sh
node examples/house-buying/portal/exchange-authority.mjs deliver willow-private/coordinator ROLE REVISION FIRM_EVIDENCE_SHA256 signed-authority.json
```

The coordinator rechecks the dossier, role, case, current ledger, agreed day, signature and expiry. Replaying a verified decision returns the original receipt. The settlement driver exercises this same handoff for each party when run with `--browser-evidence`.

A second qualified buyer conveyancer can use the `relief` credential in a fresh legal workspace. Run `node examples/house-buying/portal/claim-race-check.mjs willow-legal` on a fresh workspace to test two independent claims on one review. The test starts the local legal model.

To see progress across roles, select **Watch shared progress** after refreshing a case. Returning to the tab or reconnecting reads the latest authorised snapshot. Watching stops after 24 reads or when you sign out. Select the control again to resume. The shared sequence counts public case changes. Firm-private findings and notes stay in the firm workspace.


### Record a client's instruction

In **Sale and dates**, sign in as the buyer or seller and refresh the case. Enter the earliest and latest acceptable case days and choose the matching personal signing key from `sale/credentials`. Select **Sign client instructions** and save the signed file. In the bundled visitor, save the downloaded file in `willow-visitor/instructions/` under its suggested filename within five minutes. The launcher submits it and the signed coordinator records the availability. For separately prepared workspaces use the following command.

```sh
node examples/house-buying/portal/record-instruction.mjs willow-visitor/sale/coordinator signed-instruction.json
```

The signature binds the case, client, availability and expiry. Replaying the identical instruction returns the existing record. Both clients can then propose a date within their own window.


Before countersignature, the assigned author can withdraw a submission. An independent peer can inspect the document and return it for revision. Refresh the author’s inbox, update the findings and submit again. The same task keeps its claim, original document and revision history. A stale countersignature is rejected.


In the bundled visitor, a submitted buyer-firm price proposal is automatically delivered to the sale coordinator. The estate agent signs in to **Estate portfolio**, selects **Check survey proposal**, verifies the amount and chooses **Request both client decisions**. The launcher then opens the durable agreement and publishes a price request for each client in turn. In **Sale and dates**, the buyer selects **Check proposed price**, chooses their personal key and signs. The seller repeats this in a separate session. **Check instruction delivery** looks up the saved receipt. Restarting the launcher resumes the same agreement. The accepted price changes only after both decisions are delivered.

To cancel a claimed document review, the current reviewer selects **Cancel claimed review**. The task leaves the workforce inbox. Deliver the usual notification and choose **Collect review outcome** as the case operator. Opening another review creates a fresh execution and preserves the cancelled one.

In **Seller enquiries**, sign in as the seller to fill in the property alterations questionnaire. The seller's conveyancer can read the latest disclosure. If another submission has changed the revision, refresh and review the saved answers before submitting again.

In **Sale and dates**, each assigned participant can see when the accepted offer is ready to exchange. Both parties' instructions, both legal authorities, a reconciled ledger and an agreed completion day must refer to the active deal. A proposed price change or withdrawal prevents exchange.

In **Seller enquiries**, choose **Read latest statement**. The first statement becomes available once the clerk has reconciled the sale. The seller and their conveyancer see the offer revision, sale price, mortgage redemption and estimated proceeds. A statement describes its printed revision. For the currently accepted offer, open **Sale and dates**.

Each conveyancer downloads their own signed exchange authority. In a bundled visitor, save the file as `instructions/buyer-exchange-authority.json` or `instructions/seller-exchange-authority.json` inside the private visitor directory. The launcher checks it against the operator's pinned firm dossier and the coordinator's current ledger and agreed day. The documented request command pins the dossier. Once both authorities have been recorded, sign into **Sale and dates** with the separate `sale/credentials/coordinator` credential. Refresh the sale, enter an exchange reference and choose **Record authorised exchange**. This credential is for the local operator.

In **Sale and dates**, the settlement clerk signs in with `sale/credentials/settlement_clerk`. Open the accepted offer and enter the mortgage advance, buyer fees, deposit and seller's mortgage redemption in pounds. **Confirm settlement figures** reconciles the ledger for that exact revision. The private seller statement then becomes available. For the original synthetic offer, use £500,000, £2,000, £62,500 and £400,000 respectively.

After exchange, use three separate sessions for the synthetic completion day, independent funds confirmation and title registration. The credentials are `sale/credentials/clock`, `sale/credentials/funds_verifier` and `sale/credentials/registrar`. Advance the clock to the agreed case day and record independent receipt of the synthetic funds. The coordinator can then record completion, provided all payment holds have been cleared. The estate agent records the key handover and the registrar records registration.

The seller and their conveyancer can use **Read enquiry history** to inspect the latest 16 revisions and their recorded review notes. The buyer's firm receives the separately authorised response. In **Cited advice**, questions and draft replies stay in the current topic and role session. Use a versioned source button to open the underlying passage.

In **Funding and gifts**, the buyer sees the amounts allocated to the offer. The buyer conveyancer also sees the verified source count and cleared reviews from the private readiness record. An allocation can cover the price before the firm has verified the supporting evidence.

In **Seller enquiries**, the seller conveyancer opens the original contract pack. The reference amendment becomes available after the independently approved enquiry reaches that firm. Both are fictional plain-text source documents. The original and tracked DOCX for human review are in **Contract review**.

For title research, claim the contract as the buyer conveyancer and choose **Research title covenant**, then **Collect research**. Open the title-register citation to read the passage used by the reviewer’s delegated execution.

When the seller needs to provide consent as well as a completion certificate, enter both questions before submitting the reviewed DOCX. The independent peer sees both questions before countersigning. In **Seller enquiries**, use **Evidence subject** to switch between them. Use `certificate.md` for the extension enquiry and `covenant-consent.md` for the consent enquiry. Each enquiry has its own attachment, review history and acceptance.

### Which documents can enter the demo?

The local profile admits the supplied synthetic documents by content. The editor provider checks the assigned case, task revision and case-scoped filesystem grant. It accepts a returned DOCX only when its original and revised SHA-256 digests match the case editor’s attestation. Unrecognised or changed bytes fail before a version is attached. The preview checks the digest, reads only the bounded Word document XML part and rejects DTD and entity declarations. The gift and seller evidence flows likewise accept the configured fixture bytes for their document type.

The demo has no antivirus scanner. For an editor that accepts arbitrary uploads, the editor provider must quarantine incoming bytes and issue its digest attestation only after a clean scan and document validation. A missing verdict, a scan error or a changed digest must leave the file unavailable for preview, download and review. Arbitrary customer document intake remains unqualified.

In **Funding and gifts**, the separate `funding/credentials/funding_officer` credential can confirm the sources behind the accepted price. Select **Read accepted offer**, choose a source, enter its amount and select its document. For the original offer, use `mortgage.md` (£500,000), `savings.md` (£100,000) and `gift.md` (£25,000). For the accepted £615,000 revision, use `mortgage-revised.md` (£500,000), `savings-revised.md` (£90,000) and the same gift declaration. Refresh the accepted offer to see the verified count. Funding verification and human clearance have separate counts.

### Clear the buyer firm's findings and request exchange

Keep the visitor directory private. In **Funding and gifts**, the funding verifier checks the mortgage, savings and gift documents against the accepted offer. The buyer firm claims the submitted gift declaration. In **Cited advice**, the buyer firm runs the AML worker and keeps its execution receipt. After both seller enquiries have been accepted, the operator can collect evidence for the three decisions. Substitute the offer revision and the firm's AML execution ID from the browser.

```sh
node willow-visitor/collect-review-support.mjs willow-visitor REVISION AML_EXECUTION_ID
```

The buyer conveyancer signs in to **Funding and gifts**, opens the accepted offer, reads the evidence for each legal finding and approves each separately. The gift review specialist uses the credential in `funding/credentials/aml_specialist` to review the gift declaration and AML draft. The signed store checks the offer revision, finding version, evidence digest and collector's attestation for each decision.

After both clients have agreed a date and the settlement clerk has reconciled the ledger, prepare one request per firm. These commands derive the requests from the firm's verified case records. Each conveyancer inspects and signs their own request in **Sale and dates**.

```sh
node willow-visitor/exchange-authority.mjs visitor-request willow-visitor buyer REVISION buyer-request.json
node willow-visitor/exchange-authority.mjs visitor-request willow-visitor seller REVISION seller-request.json
```

### Session, event and trace contracts

Each of the six gateway origins issues its own short-lived access tokens. A client supplies the role credential to `/local-access-token`, uses `identity()` and `discover()` to select its actions, and calls `invoke()` with the application, capability and JSON input. A runnable receipt supplies the execution ID for `resume()`. A waiting execution persists across gateway and browser restarts. Reauthenticate to the same origin and retrieve the assigned work there. The human who claims a task uses a separate reviewer-owned execution for delegated research. [Client implementation](../../../sdk/packages/client/src/index.ts) · [Gateway session and access binding](app.jsx)

The shared sale projection contains the offer revision and a separate monotonically increasing public sequence. A participant can reconnect using the last observed sequence, read the authoritative snapshot and render one notification for the change. Private task revisions and case stages belong to their issuing applications. Correlate cross-firm instructions by signed case ID, offer revision and originating execution. Include the originating deployment when comparing execution IDs across hosts. [SDK observation API](../../../sdk/packages/client/src/projection.ts) · [Public sequence](record-plan.json) · [Reconnect control](case-updates.jsx)

The browser qualification exports Chromium trace events for at most 256 completed gateway POST requests. Each role session has an anonymous lane. The trace contains allowlisted paths, response status, start time and duration. Use the signed execution and business receipts for outcome and authority checks. Credentials, request bodies, retrieved documents and model output stay out of the browser trace. [Recorder](browser-trace.mjs) · [Five-role sample](../../../docs/evidence/pr-18/intake-trace.json)
