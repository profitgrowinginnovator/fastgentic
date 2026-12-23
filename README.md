# Fastgentic

**Build a business application in JSON. Ship it as signed WebAssembly. Get the JSON back whenever you need it.**

A flight gets cancelled. An assistant finds two ways home. A rule checks the fare against company policy. A manager approves the exception from their phone. The next morning, the traveller opens the same case and sees what happened, who approved it and why.

Fastgentic runs that whole process. You describe the work, the people, the data and the permissions in JSON. A Rust host runs the signed application, saves its progress and resumes it after a restart. The shared webchat turns the current state into forms, documents, decisions and conversation.

[Try a demo](#try-a-demo) · [Build your first application](#build-your-first-application) · [Explore the JSON](docs/application-blueprint.md) · [Read the architecture](ARCHITECTURE.md)

## One property, five people

The price of 18 Willow Avenue drops by £10,000. The buyer reviews the new offer, uploads evidence and waits for the seller. When both agree, the buyer’s conveyancer gets the contract. The seller’s conveyancer compares the very same revision before countersigning. The estate agent can release the keys after completion.

[![Buyer reviewing the revised £625,000 offer and an outstanding contribution statement](docs/demos/screens/buyer.png)](docs/demos/webchat.md#one-property-five-people)

| Choose an assigned sale | Check the revision before signing |
| --- | --- |
| [![Buyer’s conveyancer sees the signing request below the matter summary](docs/demos/screens/signature.png)](docs/demos/screens/signature.png) | [![Seller’s conveyancer can inspect the revision and countersign](docs/demos/screens/countersign-dark.png)](docs/demos/screens/countersign-dark.png) |

[Follow the five-role walkthrough](docs/demos/webchat.md) · [Buyer on a phone](docs/demos/screens/buyer-phone-dark.png) · [Seller on a phone](docs/demos/screens/seller-phone.png) · [See pending case reviews](docs/demos/screens/case-reviews.png) · [Try the same sale with two AI analysts](docs/demos/webchat.md#try-the-same-sale-with-two-ai-analysts)

**Try the five-role preview with a prepared local workspace.** Follow the [setup and test guide](docs/demos/webchat.md#launch-a-prepared-five-role-preview). Select a sale in a private terminal. Each command opens five authenticated tabs with synthetic records and simulated settlement.

```sh
fastgentic demo run house-buying --local-profiles "$PROFILES"
fastgentic demo run house-buying-assisted --local-profiles "$PROFILES"
```

Both modes use the same webchat. In assisted mode two local AI analysts can flag evidence for the conveyancers. People make the decisions. The [published demo](#buy-or-sell-a-home) still uses the earlier website and separate browser profiles.

## A look inside the review desk

Open a flagged invoice, compare the purchase order with the delivery record and decide whether to release it. In customer onboarding, see which evidence is missing and what the customer needs to do next.

[![Fastgentic invoice and onboarding review desk with amounts, priorities and row actions](docs/prototypes/pc15/screens/desk-1440-light.png)](docs/prototypes/pc15/README.md)

| Investigate a price difference | Check company ownership |
| --- | --- |
| [![Invoice evidence and available actions](docs/prototypes/pc15/screens/variance-detail-1440-light.png)](docs/prototypes/pc15/screens/variance-detail-1440-light.png) | [![Customer ownership evidence in webchat](docs/prototypes/pc15/screens/ownership-detail-1440-light.png)](docs/prototypes/pc15/screens/ownership-detail-1440-light.png) |

[Try the review desk](#sign-in-to-a-local-webchat) · [See mobile onboarding](docs/prototypes/pc15/screens/consent-detail-390-dark.png) · [Explore shared claims](docs/prototypes/pc15/team.md)

## What will you build?

| You decide | Fastgentic handles | Explore |
| --- | --- | --- |
| Which steps always happen in order? | **Flows** branch on facts, call capabilities, wait for events and resume from saved progress. | [Travel disruption](docs/tutorials/deterministic-flow.md) |
| Where can AI help? | **Agentic workers** use scoped tools and model profiles. A separate decision model can answer a bounded question for a worker or a deterministic flow. | [Rig and decision models](docs/application-blueprint.md#give-a-worker-one-job) |
| Who must approve? | **Human workers** get an inbox with deadlines, evidence, delegation, escalation and a decision history. | [Review a contract](docs/tutorials/human-task.md) |
| What can the assistant cite? | **Knowledge retrieval (RAG)** searches permitted documents and checks the cited version before disclosure. | [Policy search](docs/tutorials/knowledge-rag.md) |
| What records does the business own? | **Custom systems of record** define entities, relationships, validation rules and transactions. | [Stock and suppliers](docs/application-blueprint.md#model-your-own-records) |
| What starts the work? | **Events and timers** wake waiting flows. A signed schedule starts a flow, agentic worker, event or human task once or on a recurring calendar. | [Schedule work](docs/application-blueprint.md#start-on-a-schedule) |
| What should people see? | **JSON-render** presents the next permitted action in a shared workspace. The server checks it again at submission. | [Embed webchat](docs/sdk/release-quickstart.md) |

This table describes the source project. The five demos below use a published release. The [source guide](docs/application-blueprint.md) identifies features that require a newer build.

### Change the rule, keep the application

Suppose an outage affects eleven customers. Should the team close it automatically if the model says everything looks fine? This rule in the [incident worker](examples/workers/incident.json) marks it for human review. A [flow with a work queue](docs/application-blueprint.md#put-the-decision-in-the-right-inbox) can then assign the review.

```json
{
  "fields": {
    "outage": { "type": "boolean" },
    "affected": { "type": "integer", "min": 0, "max": 200 }
  },
  "condition": "outage && affected > 10"
}
```

Change `> 10` to `>= 10` and the tenth customer now triggers review too. Test the boundary, sign a new build and activate it for new cases. The same worker runtime also [reviews invoices](examples/invoice/application-ai.json) using completely different facts and rules.

## Install Fastgentic

With [Cargo Binstall](https://github.com/cargo-bins/cargo-binstall#installation) installed, run

```sh
cargo binstall fastgentic
```

Run the same command again to get the latest version.

The CLI ships for macOS, Windows and GNU/Linux on x86-64 and ARM64. The prepared websites require **Apple Silicon macOS**. [Installation and troubleshooting](docs/demos/getting-started.md)

## Try a demo

**Have five minutes?** Start with [Network Desk](#explore-a-network). It needs no model download. To work through a decision with the new webchat, see the [source walkthrough](docs/demos/webchat.md) for invoices, onboarding and conveyancing.

For a published website, pick one pair of commands. The first fetches a verified snapshot. The second starts a private session and opens the website. No checkout or frontend build is needed. All scenarios use sample data. If a website asks you to sign in, [retrieve the session credentials in a private terminal](docs/demos/getting-started.md#open-your-first-website).

### Sign in to a local webchat

Run a current webchat demo with `fastgentic demo run DEMO` in a private terminal. The launcher asks your browser to open one signed-in tab per verified participant and prints a labelled **Invite code** for each. It uses a one-time launch ticket for each tab. Your browser decides whether to open tabs or windows.

To open the demo yourself, add `--no-open`. Visit the printed loopback URL, paste a participant's code into **Invite code** and select **Open workspace**. Use this fallback after a page reload or if the one-minute launch link expires. Keep the terminal open. No file upload or email service is needed.

For the [invoice and onboarding review desk](docs/prototypes/pc15/README.md), first build the private SDK profile and web assets described in the [durable setup guide](docs/prototypes/pc15/durable.md) through the web build. Then run the current CLI from the repository root.

```sh
target/release/fastgentic demo run target/durable --local-webchat target/web-durable
```

Try **Release to payment queue** on Northbank Print to schedule a payment, or **Record consent** on Noor Hamid to continue to identity and address checks. **Back to list** keeps your place and shows the latest stage. In the [durable review profile](docs/prototypes/pc15/durable.md), sign back in with the same invite code to continue after a restart.

Treat every code as private. Redirecting input or output, `--json` and `--quiet` suppress codes and automatic sign-in. Only use trusted local web assets with synthetic accounts. See the [multi-user setup and browser checks](docs/prototypes/pc15/team.md). The five published snapshots below keep their original sign-in methods. Organisational deployments use [SSO](docs/operations/oidc.md).

### Explore a network

Start here for a quick tour without a model download. Look up a device, follow its connections and inspect the saved investigation. [Network Desk walkthrough](examples/network/README.md)

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.1:examples/network/demo.json
fastgentic demo run network
```

[![Trace a device in Network Desk](docs/evidence/pr20-add/network-desk.png)](docs/evidence/pr20-add/network-desk.png)

### Buy or sell a home

Negotiate a £625,000 sale, request a missing document and review a contract as a buyer, seller, estate agent or conveyancer. Completion and registration are simulated. Use separate browser profiles for each participant. Install [Ollama](https://github.com/ollama/ollama/releases/tag/v0.40.21) first and use Chromium for signing. Allow 16 GB of RAM and 8 GB of free space, including about 3.4 GB for models. [House Buying walkthrough](examples/house-buying/README.md)

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.1:examples/house-buying/demo.json
fastgentic demo run house-buying
```

[![Property sale in the published website](docs/evidence/pr20-add/house-buying-sale.png)](docs/evidence/pr20-add/house-buying-sale.png)

To sign in as the buyer, find the session ID and use it in the second command in a private terminal. Keep credentials out of screenshots.

```sh
fastgentic demo sessions house-buying
fastgentic demo credentials house-buying SESSION_ID --role sale/buyer --show
```

The [new signed workspace](examples/house-buying/portfolio/README.md#open-in-the-shared-webchat) follows the source branch. Its screens and document workflows differ from this published snapshot.

### Get home after a cancelled flight

Compare a £145 train with a £385 flight, check travel policy and ask a manager for approval. Install [Ollama](https://github.com/ollama/ollama/releases/tag/v0.40.21) first. The policy search uses local embeddings. The travel suppliers are simulated. [Travel walkthrough](examples/travel/centre/README.md)

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.1:examples/travel/demo.json
fastgentic demo run travel
```

[![Check the result of the travel policy decision](docs/evidence/pr20-add/travel-policy-completed.png)](docs/evidence/pr20-add/travel-policy-completed.png)

### Validate an invoice

Change the approval input and see how the signed validator responds. This demo checks a supplied approval flag and moves no money. [Invoice walkthrough](examples/invoice/README.md)

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.1:examples/invoice/demo.json
fastgentic demo run invoice
```

[![Inspect the signed invoice validation result](docs/evidence/pr20-add/invoice-validation.png)](docs/evidence/pr20-add/invoice-validation.png)

### Follow an execution

Open a read-only timeline of signed invoice and network operations. Inspect which step ran, which component answered and what the system saved. [Explorer walkthrough](examples/explorer/README.md)

```sh
fastgentic demo prepare github:profitgrowinginnovator/fastgentic@v0.3.1:examples/explorer/demo.json
fastgentic demo run explorer
```

[![Follow an execution in the read-only explorer](docs/evidence/pr20-add/execution-explorer.png)](docs/evidence/pr20-add/execution-explorer.png)

### Come back to your work

Press Ctrl-C to stop the services. To reopen the same case, use the session ID shown by the first command.

```sh
fastgentic demo sessions house-buying
fastgentic demo run house-buying --resume SESSION_ID
```

Replace `house-buying` with any demo name. A fresh run creates a separate case. A resumed case keeps its original runtime and application. [Versions, credentials and storage](docs/demos/README.md)

## Build your first application

Start with a small flow you can inspect end to end. The generated application takes a message and returns it. Open `application.json` to see the input, the rule that rejects empty messages and the output mapping.

<!-- hello-start -->

```sh
fastgentic init hello
cd hello
fastgentic validate application.json
fastgentic build application.json -o application.wasm
fastgentic build infrastructure.json -o infrastructure.wasm
fastgentic test application.json
fastgentic run application.wasm --profile local
```

In a second terminal, change into the same hello directory and run these commands.

```sh
fastgentic invoke hello.echo --input input.json
fastgentic inspect application.wasm
fastgentic export application.wasm -o exported.json
```

The completed execution contains the output `{"message":"hello"}` in its `output_json` field. Stop the service with Ctrl-C. The project retains its execution history under `.fastgentic/state`.
<!-- hello-end -->

### Make a change and take it with you

Open `exported.json`. Fastgentic recovered the canonical application definition from the verified component. Formatting and file includes may differ from the original. The definition excludes your private key, credentials, database contents and execution history.

First rebuild the export unchanged. Then try changing the branch’s `equals` value from `""` to `"blocked"`. The revised flow rejects that word instead of an empty message. Keep the same field names so the exported input and output schemas still match. Use a new output filename for each revision.

```sh
fastgentic validate exported.json
fastgentic build exported.json -o revised.wasm
fastgentic inspect revised.wasm
fastgentic export revised.wasm -o revised.json
```

Keep the release and route files beside each WASM artifact. Existing executions keep their version. A compatible update can change the business rules without rebuilding the host or webchat.

Then adapt an [example](examples/README.md), [embed a signed application in your app](docs/sdk/release-quickstart.md), or [add an extension](docs/extensions.md). Contributors can use the [source website setup](docs/demos/source-development.md) and [contributing guide](CONTRIBUTING.md).

[CLI reference](docs/cli.md) · [Getting started](docs/getting-started.md) · [Troubleshooting](docs/troubleshooting.md) · [Architecture](ARCHITECTURE.md).

## Take it further

- [Build a composed application](docs/tutorials/composed-application.md) and [configure model profiles and secrets](docs/configuration-and-secrets.md).
- [Understand signing and permissions](SECURITY.md), [choose infrastructure](docs/infrastructure.md) and [plan a private Cloud Run deployment](docs/deploy/gcp-cloud-run.md). Cloud resources may incur charges.
- [Contribute to Fastgentic](CONTRIBUTING.md) or explore the [project vision](VISION.md).

## Licence

Fastgentic is available under the [MIT License](LICENSE). Third-party notices accompany each release.
